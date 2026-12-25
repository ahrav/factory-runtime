#!/usr/bin/env bash
# The one command: runs the README's three checks, holds the tree's pins to docs/VERSIONS.md,
# builds an earlier commit beside the head, by default its merge base with refs/remotes/origin/main
# or else its first parent, starts the pinned Temporal server on a
# PostgreSQL cluster of its own as processes of the caller, runs every test marked #[ignore] on
# them and then, alone, the case that stops and starts the
# cluster, and stops and removes what it started, also behind a failed step or an interrupt. Given
# arguments whose first word is not `stack`, it runs them as one command on the stack in place of
# those tests and that case, and builds an earlier commit for it only where
# FACTORY_RUNTIME_REPLAY_BASE names one. Its status is that of its first failed step.
#
# With the first word `stack` it runs none of the three checks, no earlier build and no test: it
# holds the pins, checks the prerequisites and the ports, starts the same stack, registers the
# namespace `default`, prints the line for another shell, and serves until a HUP, an INT or a
# TERM, behind which it stops and removes what it started. It reads no other argument.
#
# With the one word `cases` it passes over the three checks and does the rest of a run with no
# argument. The three checks and `./check.sh cases` are together what `./check.sh` runs, so two
# hosts can share a run.
set -euo pipefail
# Job control would make setsid fork and exit 0, so run would wait on that launcher, not the step.
set +o monitor
serve=
[ "${1:-}" != stack ] || serve=1
cases=
[ "$#" -ne 1 ] || [ "$1" != cases ] || { cases=1; shift; }
unset "${!STACK_@}" "${!PG@}" "${!SQL_@}" "${!TEMPORAL_@}" FACTORY_RUNTIME_REPLAY_PROGRAM
# Clearing inherited git paths lets git find the repository from the tree itself, and a shallow
# file or a graft file of the caller's changes no history git reads.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_SHALLOW_FILE \
    GIT_GRAFT_FILE
# A CDPATH of the caller's would lead a cd by a relative word, as the one into the tree where
# the command is called by a relative path, into a directory of that name under one of its
# parts.
unset CDPATH
# A caller's options of tar would filter what the archive's and the earlier commit's
# extractions lay.
unset TAR_OPTIONS

# The pins. docs/VERSIONS.md names each one; the toolchain's pin is in rust-toolchain.toml and the
# SDK's in Cargo.lock.
TEMPORAL_VERSION=1.32.4
TEMPORAL_SHA256_LINUX_ARM64=d6888a596f677a4b73bdba975a696c3f94a83d8254e5f92b0d760d5c3d9b5715
TEMPORAL_SHA256_LINUX_AMD64=ea538f63d02a457e00780411768fd0eedaef4077b8c232db2293c7ce6b8250d4
POSTGRES_MAJOR=19

# Working values: how long the server's frontend may take to serve; how long a job, what is left
# of its process group, or the server may take to stop once signalled, and then to end once
# killed; how many bytes of a log a failure prints; and the largest download the fetch takes,
# about three times the size of the arm64 archive.
FRONTEND_WAIT_SECONDS=120
STOP_WAIT_SECONDS=30
KILL_WAIT_SECONDS=5
LOG_BYTES=16384
FETCH_BYTES=268435456

PORT_BASE=${FACTORY_RUNTIME_PORT_BASE:-17230}
CACHE=${FACTORY_RUNTIME_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/factory-runtime}
NAMESPACE=factory-runtime-check
# The namespace that the word `stack` registers, the README's example's, and how long it keeps a
# closed update: a working value.
SERVE_NAMESPACE=default
SERVE_RETENTION=86400s

# The script resolves the caller's relative paths against the caller's directory before the cd.
# Step 2 checks the physical TMPDIR path so the character restriction applies to symlink targets.
# Prefixing a relative TMPDIR with ./ makes cd resolve it from the working directory and treat -
# as a literal directory name.
case $CACHE in /*) ;; *) CACHE=$PWD/$CACHE ;; esac
case ${TMPDIR:=/tmp} in /*) ;; *) TMPDIR=./$TMPDIR ;; esac
resolved=$(cd -P -- "$TMPDIR" 2>/dev/null && pwd -P) || {
    echo "check.sh: TMPDIR names no directory: $TMPDIR" >&2
    exit 1
}
TMPDIR=$resolved
# running and owns read each job's parent and start in /proc, which must be of this shell's pid
# namespace from the first job on. The row NSpid of the shell's status lists its id in the mount's
# namespace and in each namespace below it, so a mount of an ancestor's namespace gives two ids
# where the shell's number is the same in both: one id, the shell's, is a mount of its own
# namespace. A kernel older than 4.1, one built without pid namespaces, or a sandbox that writes
# no such row is refused as well.
{ while read -r key ids || { key=; false; }; do [ "$key" != NSpid: ] || break; done; } 2>/dev/null \
    </proc/self/status && [ "$key" = NSpid: ] && [ "$ids" = "$$" ] || {
    echo "check.sh: /proc is not of this shell's pid namespace" >&2
    exit 1
}
case ${RUSTC:-} in /* | '') ;; */*) RUSTC=$PWD/$RUSTC ;; esac
# Cargo gives the exported RUSTC precedence over its configured compiler.
export RUSTC=${RUSTC:-rustc}

cd "$(dirname "$0")"
repo=$(pwd)

fail() {
    echo "check.sh: $*" >&2
    exit 1
}

step() {
    echo "check.sh: $*" >&2
}

# setsid would read a first word that starts with - as an option of its own.
case ${1:-} in -*) fail "the command given starts with -, which no command's name does" ;; esac

# The cleanup's record, each empty until it is set: what the command made or started, the signal
# it ends by, what it could not remove, and what stood behind its KILL.
scratch=
tests=
partial=
cluster=
server_pid=
server_pid_start=
job=
job_start=
signal=
removed=
standing=

# now uses whole seconds from /proc/uptime, so wall-clock adjustments leave each deadline
# unchanged.
now() {
    local uptime
    read -r uptime _ </proc/uptime
    echo "${uptime%.*}"
}

# now_hundredths counts hundredths of a second from the same clock, which counts from boot; the
# stop's and the readiness wait's deadlines read it, and its two digits behind the point hold each
# wait to its whole interval within a hundredth of a second.
# Both waits require a readable `/proc/uptime` whose first field advances in hundredths; a failed
# read, a different scale or whole-second resolution can invalidate their deadlines.
now_hundredths() {
    local uptime
    read -r uptime _ </proc/uptime
    echo $((10#${uptime/./}))
}

# record sets stat to the process $1's record in /proc, read whole, so that a name with a line
# break cuts none short. It returns 1 where none could be read, and 2 where the record holds no more
# than $2 fields behind the name, which running takes as a start that could not be read.
record() {
    local fields
    stat=
    { read -r -d '' stat </proc/"$1"/stat; } 2>/dev/null || [ -n "$stat" ] || return 1
    [[ $stat == *') '* ]] && read -ra fields <<<"${stat##*) }" && [ "${#fields[@]}" -gt "$2" ] ||
        return 2
}

# start_of sets the variable $2 to the start of the process $1, in clock ticks since boot, where
# /proc holds it, and empties it elsewhere. It reads in this shell, which holds a group's signal.
# A process id and its start name one process: the kernel gives an ended process's id again only
# behind the ids up to pid_max, so the id's new holder starts later. Given $3, it takes the start
# only of a process whose parent is $3, and sets it to -, which no record's start equals, for
# another.
start_of() {
    local stat parent=${3:-}
    printf -v "$2" %s ''
    record "$1" 20 || return 1
    # shellcheck disable=SC2086 # the fields behind the command's name split into words
    set -- "$2" ${stat##*) }
    # $1 is the variable's name, $3 the record's parent and ${21} its start.
    [[ -z $parent || $3 = "$parent" ]] || { printf -v "$1" %s -; return 0; }
    printf -v "$1" %s "${21}"
}

# running checks $1 against the shell's running jobs and against the kernel's record of a process
# whose parent is this shell and whose start is $2, the job's start at its spawn: the kernel can
# give a reaped child's id to another process, and inside the cleanup the job table can still
# list a job that the shell has reaped. A start that could not be read takes a running child.
running() {
    local start=$2 stat
    [[ -n $1 && $'\n'$(jobs -pr)$'\n' == *$'\n'$1$'\n'* ]] &&
        record "$1" 19 || return $(($? == 1))
    # shellcheck disable=SC2086 # the fields behind the command's name split into words
    set -- ${stat##*) }
    [ "$2" = "$$" ] && [[ -z $start || ${20} = "$start" ]]
}

# owns tells whether the id $1 still names the job that started at $2: where a process holds
# the id, it is that job; where none does, a group of that id is the job's, since the kernel gives
# no new process an id that names a group. A start of - is another's: no process and no group of
# the id is the job's. Where the record cannot be read, it asks the kernel by a
# signal 0 and takes the id as the job's where no process that the caller may signal holds it.
# If the leader's record is unreadable and permission to probe it is denied, the stop can signal
# members of a group or session it does not own. Its
# limit: a job whose leader holds its id with a record that cannot be read counts as stopped, with
# its group and its session, and none of them is signalled.
owns() {
    local start
    start_of "$1" start || { [ "$2" != - ] && ! kill -0 -- "$1" 2>/dev/null; return $?; }
    [ "$start" = "$2" ]
}

# stands tells whether the job $1, started at $3, runs, or, where $2 names its process group,
# whether a signal 0 reaches a process of that group while its id is the job's, since a job's
# leader can return while its group runs on. A member that has ended answers the signal until its
# parent reaps it, so on a host whose first process reaps no adopted child the stop waits out its
# TERM and its KILL for it and then counts it as stopped. With $2 session it asks members_of,
# while the id is the job's.
stands() {
    [ "$2" != session ] || { owns "$1" "$3" && members_of "$1"; return $?; }
    running "$1" "$3" || { [ "$2" = "-$1" ] && owns "$1" "$3" && kill -0 -- "$2" 2>/dev/null; }
}

# members_of sets members to the processes of the session $1, from each process's record read
# whole: grep puts the record's path ahead of each of its lines, so a name with a line break cuts
# none short, and awk takes the fields behind its last ') '. It passes each record that is gone or
# holds too few fields and each that has ended: no signal reaches an ended one, and it works in no
# directory. The scan assumes canonical PID names and complete stat records; a short record can hide
# the last live member and let the stop pass.
# Two processes read the host's records, where a read of each in this shell took over
# a second at 3,000 processes. It tells if any. With $2 2 it reads the group $1. grep's status is
# passed over: it ends at 2 where a process's record goes between the list and its read, and at 0
# where a process ends during the scan behind the read of its record. A scan whose awk fails, or
# whose list cannot be read, tells
# that a member stands, with none to signal, so the next probe scans again. If the first
# scan of a signal phase fails, later polls do not send that phase's signal, even when they find a
# member.
members_of() {
    local list
    list=$({ LC_ALL=C grep -aH '' /proc/[0-9]*/stat 2>/dev/null || true; } |
        LC_ALL=C awk -v id="$1" -v at=$((${2:-3} + 1)) 'function take(record, rest, n, fields) {
            rest = record
            while ((n = index(rest, ") ")) > 0) rest = substr(rest, n + 2)
            if (rest != record && split(rest, fields, " ") >= 5 && fields[1] != "Z" &&
                fields[at] == id) printf "%s ", pid
        }
        {
            match($0, /^\/proc\/[0-9]+\/stat:/)
            line = substr($0, RLENGTH + 1)
            if (substr($0, 7, RLENGTH - 12) == pid) { record = record "\n" line; next }
            if (pid != "") take(record)
            pid = substr($0, 7, RLENGTH - 12)
            record = line
        }
        END { if (pid != "") take(record) }') || { members=(); return 0; }
    read -ra members <<<"$list" || { members=(); return 0; }
    [ "${#members[@]}" -gt 0 ]
}

# stop signals $2, the job $1's process id or process group, while it stands: TERM, then KILL
# once STOP_WAIT_SECONDS have passed, then KILL_WAIT_SECONDS for the KILL to take. Where the job
# runs and no group of its id stands yet, as ahead of its setsid, the signal goes to its process id.
# $3 is the job's start, which holds every signal to the job's own process. Once a probe finds the
# job ended, the stop sends nothing more, so a group that takes the id later goes unsignalled;
# the gap of one half second between two probes stays, in which the id would have to come back
# through the ids up to pid_max and lead a group whose leader has ended. It waits by probes, not
# by wait: the shell's job table can list a job that the shell has reaped, and a wait on it would
# not end; run has waited for its job, and the cleanup's shell exits behind it. It returns above 0
# where the job or a member of its group that has not ended stands behind the KILL's wait. Behind
# a group it stops what is left of the job's session the same way: the commands that the job
# started in groups of their own.
# A member's id is signalled as the scan read it: the list keeps no start of a member, so where a
# member ends and the kernel gives its id to another process between the scan and the signal, the
# signal reaches that process.
stop() {
    local deadline name grace
    for name in TERM KILL ''; do
        stands "$1" "$2" "$3" || break
        [ -n "$name" ] || { [ "$2" = "-$1" ] && ! running "$1" "$3" && ! members_of "$1" 2 &&
            break; } || return 1
        [[ $2 != session || ${#members[@]} -eq 0 ]] ||
            kill -"$name" -- "${members[@]}" 2>/dev/null || true
        [ "$2" = session ] || kill -"$name" -- "$2" 2>/dev/null ||
            ! running "$1" "$3" || kill -"$name" -- "$1" 2>/dev/null || true
        grace=$STOP_WAIT_SECONDS
        [ "$name" = TERM ] || grace=$KILL_WAIT_SECONDS
        deadline=$(($(now_hundredths) + grace * 100))
        while [ "$(now_hundredths)" -lt "$deadline" ]; do
            stands "$1" "$2" "$3" || break 2
            sleep 0.5
        done
    done
    [ "$2" != "-$1" ] || stop "$1" session "$3"
}

# A postmaster runs in its data directory, so postmaster_running rejects a stale process id whose
# new holder works outside $cluster. If the live postmaster's working-directory link cannot be read,
# cleanup can count the cluster as stopped and remove its directory.
# A record that holds bytes and whose first line cannot be read
# or is no process id counts as a cluster that runs; an empty or absent one as a stopped cluster.
# If the size of the PID file cannot be read, cleanup treats it as absent and can skip a live
# cluster.
postmaster_running() {
    local pid
    [ -s "$cluster/postmaster.pid" ] || return 1
    pid=$(head -n 1 "$cluster/postmaster.pid" 2>/dev/null) && [[ $pid =~ ^[1-9][0-9]*$ ]] || return 0
    [ "$(readlink "/proc/$pid/cwd" 2>/dev/null)" = "$cluster" ]
}

# unmounted holds where the list of mounts on its input, in the form of the kernel's list of this
# process's mounts, names no mount point at the directory $1 or below it and holds a line: an
# empty list, as of a file that gave no line, and a line cut ahead of its fifth field, the
# mount point, clear no directory. The list writes a blank,
# a tab, a line's end and a backslash as a backslash and three octal digits. The directory is
# compared as the kernel spells it: one leading slash. A mark behind the name keeps a line's end at
# the name's own end, which a command substitution drops.
unmounted() {
    local root
    root=$(cd -P -- "$1" && pwd && echo .) || return 1
    root=${root%$'\n'.}
    while [ "${root#//}" != "$root" ]; do root=${root#/}; done
    root=$root LC_ALL=C awk 'BEGIN {
        r = ENVIRON["root"]
        for (i = 1; i <= length(r); i++) {
            c = substr(r, i, 1)
            e = index(" \t\n\\", c)
            w = w (e ? "\\" substr("040011012134", 3 * e - 2, 3) : c)
        }
        # A mount below the directory begins with its name and a slash; the name of the root is that slash.
        below = w == "/" ? w : w "/"
    }
    NF < 5 || $5 == w || index($5, below) == 1 { found = 1 } END { exit found || !NR }'
}

cleanup() {
    [ -z "$job" ] || stop "$job" "-$job" "$job_start" || standing="the job $job"
    [ -z "$server_pid" ] || stop "$server_pid" "$server_pid" "$server_pid_start" ||
        standing="${standing:+$standing and }the server $server_pid"
    if [ -n "$cluster" ]; then
        # Cleanup can begin before the forked postmaster writes its id to postmaster.pid. Behind
        # the stops above it waits up to 5 s, ten ticks of half a second, for a file that holds
        # bytes; a postmaster that writes it later stays.
        for ((tick = 0; tick < 10; tick++)); do
            [ ! -s "$cluster/postmaster.pid" ] || break
            sleep 0.5
        done
        ! postmaster_running || pg_ctl -D "$cluster" -m fast -w stop >/dev/null 2>&1 ||
            ! postmaster_running || pg_ctl -D "$cluster" -m immediate -w stop >/dev/null 2>&1 || true
        if postmaster_running; then
            echo "check.sh: the cluster in $cluster did not stop; its directory stays" >&2
            scratch=
            [ "$status" -ne 0 ] || status=1
        fi
    fi
    if [ -n "$standing" ]; then
        echo "check.sh: $standing did not stop; ${scratch:+$scratch and }$tests stay" >&2
        scratch= tests=
        [ "$status" -ne 0 ] || status=1
    fi
    rm -f -- "$partial" || removed=$partial
    rm -rf -- "$tests" || removed="${removed:+$removed and }$tests"
    if [ -n "$scratch" ] && ! unmounted "$scratch" </proc/self/mountinfo; then
        echo "check.sh: $scratch was not removed, since a file system is mounted at it or below it" >&2
        [ "$status" -ne 0 ] || status=1
    else
        rm -rf --one-file-system -- "$scratch" || removed="${removed:+$removed and }$scratch"
    fi
    if [ -n "$removed" ]; then
        echo "check.sh: $removed was not removed" >&2
        [ "$status" -ne 0 ] || status=1
    fi
}

# The cleanup runs once, on every exit, and a second interrupt does not cut it short. Behind an
# interrupt the command ends by the same signal, so a caller's loop stops as well.
on_exit() {
    status=$?
    # Signals are ignored before the EXIT trap goes, so a second one cannot end the shell between.
    trap "" HUP INT TERM
    trap - EXIT
    cleanup
    if [ -n "$signal" ]; then
        trap - "$signal"
        kill -s "$signal" $$
    fi
    exit "$status"
}

# end_by saves $1, where no first signal is held, so on_exit can re-raise it after cleanup.
end_by() {
    trap "" HUP INT TERM
    signal=${signal:-$1}
    # A signal that on_exit takes before it ignores signals leaves the cleanup to on_exit, since an
    # exit inside the EXIT trap would skip it.
    [[ " ${FUNCNAME[*]} " != *" on_exit "* ]] || return 0
    exit $((128 + $(kill -l "$1")))
}

# hold retains the first trapped signal so spawn can act on it after recording the job's process
# id.
hold() {
    signal=${signal:-$1}
}

on_signals() {
    local name
    for name in HUP INT TERM; do
        trap "$1 $name" "$name"
    done
}
trap on_exit EXIT
on_signals end_by

# spawn defers handling the first HUP, INT or TERM until it records the job's process id in the
# variable named by $1, and its start in the one named by $1_start. It takes the start of a child
# of this shell alone: an id that a reaped job left to another process sets the start to -, and
# owns then takes neither a process that holds the id nor a group of it for the job.
spawn() {
    on_signals hold
    "${@:2}" &
    printf -v "$1" %s "$!"
    start_of "$!" "$1_start" "$$" || true
    on_signals end_by
    [ -z "$signal" ] || end_by "$signal"
}

# A HUP, INT or TERM delivered to the shell during the wait triggers the cleanup while job still
# holds the process id. Once the job's leader has returned, what is left of its group is stopped;
# where that stands behind its KILL, the command ends, by the job's status where it failed.
run() {
    local job_status=0
    spawn job setsid "$@"
    wait "$job" || job_status=$?
    stop "$job" "-$job" "$job_start" || standing="the job $job"
    job=
    [ -z "$standing" ] || exit $((job_status ? job_status : 1))
    return "$job_status"
}

# made runs mktemp with $@ in a child of its own that ignores HUP, INT and TERM, so an interrupt
# cannot end it between the entry's creation and its name's print; the trap runs behind the
# assignment.
made() (
    trap '' HUP INT TERM
    mktemp "$@"
)

# Prints at most LOG_BYTES of a log's last lines with the run's password masked, cut behind the
# mask, and ends the command. The password reaches awk through its environment, which no other
# user of the host can read. An entry at the log's name that is no regular file, which a read could
# wait on, is named and not read.
fail_log() {
    if [ ! -f "$2" ] || [ -L "$2" ]; then
        echo "check.sh: $(basename "$2") is no regular file; its lines are not printed" >&2
        echo "check.sh: ${*:3}" >&2
        exit "$1"
    fi
    echo "check.sh: the last lines of $(basename "$2"):" >&2
    tail -n 40 "$2" 2>&1 | PASSWORD=${STACK_POSTGRES_PASSWORD:-} \
        awk 'ENVIRON["PASSWORD"] != "" { gsub(ENVIRON["PASSWORD"], "<password>") } 1' |
        tail -c "$LOG_BYTES" >&2 || true
    echo "check.sh: ${*:3}" >&2
    exit "$1"
}

# missing refuses the program $1, which is not on the PATH, and names the next step.
missing() {
    fail "the program $1 is not on the PATH; the README lists the prerequisites"
}

# 1. Each pin of the tree stands in docs/VERSIONS.md, between backquotes. This step comes first,
# since the three checks run on the toolchain and the lock file that two of the pins name.
step "the pins against docs/VERSIONS.md"
for program in sed awk grep setsid flock; do
    command -v "$program" >/dev/null || missing "$program"
done
# grep would wait on a FIFO there for a writer, and read a device to its end.
[ -f docs/VERSIONS.md ] || fail "docs/VERSIONS.md is no regular file"
rust_channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
[[ -n $rust_channel && $rust_channel != *$'\n'* ]] ||
    fail "rust-toolchain.toml names no channel, or several, in the form channel = \"...\""
lock_version() {
    local versions
    versions=$(awk -v name="$1" '$0 == "name = \"" name "\"" {
        getline; gsub(/^version = "|"$/, ""); print }' Cargo.lock)
    [ -n "$versions" ] && [ "$(echo "$versions" | wc -l)" -eq 1 ] ||
        fail "Cargo.lock holds $1 at no version or at several: ${versions//$'\n'/ }"
    echo "$versions"
}
sdk_version=$(lock_version temporalio-sdk)
client_version=$(lock_version temporalio-client)
for pin in \
    "\`rust $rust_channel\`" \
    "\`temporal-server $TEMPORAL_VERSION\`" \
    "\`temporalio-sdk $sdk_version\`" \
    "\`temporalio-client $client_version\`" \
    "\`postgresql $POSTGRES_MAJOR\`" \
    "linux_arm64 \`$TEMPORAL_SHA256_LINUX_ARM64\`" \
    "linux_amd64 \`$TEMPORAL_SHA256_LINUX_AMD64\`"; do
    grep -qF -- "$pin" docs/VERSIONS.md || fail "the pin $pin is not in docs/VERSIONS.md"
done
# The compiler's output is read whole and held to the pin in the shell: piped into grep -q under
# pipefail, a compiler that writes a further line behind the one that matched may be ended by the
# closed pipe, and the pipe then fails though the pin matched.
toolchain=$("$RUSTC" --version) && [[ $toolchain == *"rustc $rust_channel "* ]] ||
    fail "the toolchain in use is ${toolchain-}, where the pin is $rust_channel"

# 2. The prerequisites, those of the README's list that step 1 did not check. They come ahead of
# the three checks, so a host that lacks one learns it ahead of every build. find, head and
# readlink serve the readiness probe of step 9 and the cleanup, and the probe asks find for a link
# by its target, printed once.
step "the prerequisites"
for program in initdb pg_ctl postgres git curl tar gzip sha256sum jq sync find cmp diff head readlink env; do
    command -v "$program" >/dev/null || missing "$program"
done
[ -n "$(find "/proc/$$/fd" -lname '*' -print -quit 2>/dev/null)" ] ||
    fail "find does not take the test -lname and the actions -print and -quit"
# The example's verifier runs sync FILE, which an older sync passes with its operand unread.
! sync /dev/null/absent 2>/dev/null ||
    fail "sync ends at 0 for a file that does not stand; sync FILE asks for GNU coreutils 8.24 or later"
for program in initdb pg_ctl postgres; do
    major=$("$program" --version | sed -n 's/^.* (PostgreSQL) \([0-9]*\).*$/\1/p')
    [ "$major" = "$POSTGRES_MAJOR" ] ||
        fail "$program is of PostgreSQL ${major:-unknown}, where the pin is $POSTGRES_MAJOR"
done
# initdb --show prints its settings to its error stream and creates nothing.
settings=$(initdb --show -D /nonexistent 2>&1 >/dev/null) || fail "initdb --show failed: $settings"
share=$(sed -n 's/^share_path=//p' <<<"$settings")
[ -f "$share/extension/btree_gin.control" ] ||
    fail "the PostgreSQL extension btree_gin is not installed under $share/extension"
case $TMPDIR in
*[!A-Za-z0-9/._+-]*)
    fail "TMPDIR holds a character that pg_ctl's shell command or postgresql.conf reads as" \
        "syntax; the path takes A-Z a-z 0-9 / . _ + - alone: $TMPDIR"
    ;;
esac
# Ahead of the three checks and of every build, the tracer, a prerequisite of the stack case of a
# loss of power. The probe traces true with the recorder's options short of its filter: -f follows
# a child, --kill-on-exit asks for strace 6.6 or later, and -qq, --seccomp-bpf, -y and -xx stand
# as the case gives them.
step "the tracer"
command -v strace >/dev/null || fail "the program strace is absent from the PATH"
tracer=$(strace -V 2>/dev/null | sed -n '1s/^strace -- version \([0-9][0-9.]*\).*$/\1/p') || true
printf '%s\n' 6.6 "$tracer" | sort -C -V ||
    fail "strace is of version ${tracer:-unknown}, older than 6.6"
strace -f -qq --kill-on-exit --seccomp-bpf -y -xx -o /dev/null true >/dev/null 2>&1 ||
    fail "strace refused the trace of a child with the recorder's options"

# 3. The ports: the base plus a fixed offset for each listener, each free ahead of the three
# checks and once more behind them, since a port can be taken during the builds. The names are
# those that stack/temporal.yaml reads.
ports=(STACK_POSTGRES_PORT STACK_FRONTEND_PORT STACK_FRONTEND_MEMBERSHIP_PORT STACK_FRONTEND_HTTP_PORT
    STACK_HISTORY_PORT STACK_HISTORY_MEMBERSHIP_PORT STACK_MATCHING_PORT STACK_MATCHING_MEMBERSHIP_PORT
    STACK_WORKER_PORT STACK_WORKER_MEMBERSHIP_PORT)
# Behind them stand nine for the tests: the listeners of the one server that a stack case starts
# and stops itself, on two databases of its own. The word `stack` runs no test and takes none.
[ -n "$serve" ] || ports+=(TESTS_PORT_{1..9})
step "the ports from $PORT_BASE"
case $PORT_BASE in
*[!0-9]* | ??????*) fail "FACTORY_RUNTIME_PORT_BASE is not a port number: $PORT_BASE" ;;
esac
PORT_BASE=$((10#$PORT_BASE))
# The server keeps each membership port in a column of PostgreSQL's smallint.
[ "$PORT_BASE" -ge 1024 ] && [ $((PORT_BASE + ${#ports[@]} - 1)) -le 32767 ] ||
    fail "FACTORY_RUNTIME_PORT_BASE leaves its ${#ports[@]} ports outside 1024 to 32767, the" \
        "limit of the server's membership ports: $PORT_BASE"
listening() {
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}
free_ports() {
    local offset port
    for offset in "${!ports[@]}"; do
        port=$((PORT_BASE + offset))
        printf -v "${ports[offset]}" %d "$port"
        ! listening "$port" || fail "the port $port is taken; name the first of ${#ports[@]} free" \
            "ports in FACTORY_RUNTIME_PORT_BASE"
    done
}
free_ports

# 4. The three checks, which the words `stack` and `cases` skip. The plain run of cargo test here
# and the runs of steps 11 and 12, which runs where no argument is given, take a TMPDIR of their
# own, which the cleanup removes, so a test that an interrupt ends leaves no entry in the caller's.
if [ -z "$serve" ]; then
    tests=$(made -d "$TMPDIR/factory-runtime-tests.XXXXXX")
    if [ -z "$cases" ]; then
        step "the three checks"
        run cargo fmt --all --check
        run cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
        TMPDIR=$tests run cargo test --workspace --all-features --locked
    fi
    ignored=$(cargo test --workspace --all-features --locked -- --ignored --list 2>/dev/null) ||
        fail "cargo test failed to list the tests marked #[ignore]"
    [[ $ignored == *': test'* ]] || fail "no test is marked #[ignore]"
    free_ports
fi

# 5. The server's archive for this platform, held to its sha256 on every run, and the scratch
# directory that the stack works in. One command
# substitution reads the platform: bash 5.2 parses a word's second one with a signal pending from
# the first, fails the signal's trap on a syntax error, and ends at status 2, not by the signal.
platform=$(uname -sm)
case $platform in
"Linux aarch64" | "Linux arm64") arch=arm64 sum=$TEMPORAL_SHA256_LINUX_ARM64 ;;
"Linux x86_64" | "Linux amd64") arch=amd64 sum=$TEMPORAL_SHA256_LINUX_AMD64 ;;
*) fail "the platform $platform has no pinned archive" ;;
esac
archive_name=temporal_${TEMPORAL_VERSION}_linux_${arch}.tar.gz
archive=$CACHE/$archive_name
scratch=$(made -d "$TMPDIR/factory-runtime-check.XXXXXX")
step "the stack in $scratch"
# tar extracts the copy in the scratch directory whose sum was checked, since the cache's entry
# can change after the check.
copy=$scratch/$archive_name
# held leaves the copy's sum in digest.
held() {
    digest=$(sha256sum <"$copy") && digest=${digest%% *} && [ "$digest" = "$sum" ]
}
# The cache's entry is taken where it is a regular file and no link.
if [ -L "$archive" ] || { [ -e "$archive" ] && [ ! -f "$archive" ]; }; then
    fail "the cache's entry $archive is a link or no regular file; check.sh takes a regular file"
fi
if [ -f "$archive" ]; then
    cp -- "$archive" "$copy"
    if ! held; then
        # The entry goes where its sum still equals the failed copy's, so another run's
        # publication ahead of this compare stays; one that lands between the compare and the
        # removal is removed all the same.
        entry=$(sha256sum <"$archive") || entry=
        if [ -n "$digest" ] && [ "${entry%% *}" = "$digest" ]; then
            rm -f -- "$archive"
            fail "the archive $archive_name is not at its pinned sha256; it is removed"
        fi
        fail "the archive $archive_name is not at its pinned sha256; the cache's entry changed" \
            "or went since its copy, and check.sh leaves it"
    fi
else
    step "fetching $archive_name"
    run curl --disable --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
        --connect-timeout 30 --max-time 900 --max-filesize "$FETCH_BYTES" --output "$copy" \
        "https://github.com/temporalio/temporal/releases/download/v$TEMPORAL_VERSION/$archive_name"
    held || fail "the fetched $archive_name is not at its pinned sha256"
    mkdir -p -- "$CACHE"
    partial=$(made "$archive.XXXXXX")
    cp -- "$copy" "$partial"
    mv -T -- "$partial" "$archive"
    partial=
fi
run tar --no-same-owner -xzf "$copy" -C "$scratch" temporal-server temporal-sql-tool
rm -f -- "$copy"

# 6. The earlier build, for the two-build runs (docs/VERIFICATION.md, "Replay across two
# builds"): the commit that FACTORY_RUNTIME_REPLAY_BASE names, else the merge base of HEAD and
# refs/remotes/origin/main where it is another commit than HEAD, else the first parent of HEAD,
# built by the pinned toolchain for the compiler's host in one directory of the cache, with a copy
# of its program in the scratch directory for the ignored tests or the command given. Where the
# variable is unset and no such commit stands
# in a repository whose top level is the tree, one line says that the two-build runs did not run.
# For a command given the stage builds the commit that the variable names and no other: with none
# named, and with the word `stack`, it is passed over with nothing said.
# Behind the build, where no command is given, the stage has the script of two builds replay the
# walks of that commit and of HEAD
# under each other and hold the kinds that the kept line declares, tests/replay_walk/kept; behind a
# commit named by the variable, other than the default's, a changed line is reported and not held.
# Replacement refs are off, so that each git call reads the commit the stage names.
export GIT_NO_REPLACE_OBJECTS=1
earlier=
hold=default
if [ -n "$serve" ] || { [ $# -gt 0 ] && [ -z "${FACTORY_RUNTIME_REPLAY_BASE:-}" ]; }; then
    :
elif [ -n "${FACTORY_RUNTIME_REPLAY_BASE:-}" ]; then
    command -v git >/dev/null || fail "FACTORY_RUNTIME_REPLAY_BASE is set, and git is not on the PATH"
    top=$(git rev-parse --show-toplevel 2>/dev/null) && [ "$top" -ef "$repo" ] ||
        fail "FACTORY_RUNTIME_REPLAY_BASE is set, and the tree is the top level of no repository"
    # The caller's words resolve to one id first, since git reads the rest of a word behind a colon
    # as a path; that id is then held to a commit.
    earlier=$(git rev-parse --verify -q "$FACTORY_RUNTIME_REPLAY_BASE") &&
        earlier=$(git rev-parse --verify -q "$earlier^{commit}" 2>/dev/null) &&
        [[ $earlier =~ ^[0-9a-f]{40}([0-9a-f]{24})?$ ]] ||
        fail "FACTORY_RUNTIME_REPLAY_BASE names no commit: $FACTORY_RUNTIME_REPLAY_BASE"
    by="the commit that FACTORY_RUNTIME_REPLAY_BASE names"
    # The default's commit, as the last branch finds it with the variable unset, a failed lookup or
    # merge base among it: a guess would name the base `hand` and hold no declaration.
    default=
    exists=0
    git show-ref --exists refs/remotes/origin/main 2>"$scratch/base" || exists=$?
    base=$(git show-ref --verify --hash refs/remotes/origin/main 2>>"$scratch/base") ||
        [ "$exists" -eq 2 ] || [ "$exists" -eq 129 ] ||
        fail "git show-ref failed: $(head -n 1 "$scratch/base")"
    [ -z "$base" ] || default=$(git merge-base HEAD "$base" 2>"$scratch/merge-base") ||
        { [ $? -eq 1 ] && [ ! -s "$scratch/merge-base" ]; } ||
        fail "git merge-base failed: $(head -n 1 "$scratch/merge-base")"
    [ -n "$default" ] && [ "$default" != "$(git rev-parse --verify -q 'HEAD^{commit}')" ] ||
        default=$(git rev-parse --verify -q 'HEAD^1^{commit}') || default=
    [ "$earlier" = "$default" ] || hold=hand
elif ! command -v git >/dev/null; then
    step "the two-build runs did not run: git is not on the PATH"
elif ! top=$(git rev-parse --show-toplevel 2>/dev/null) || [ ! "$top" -ef "$repo" ]; then
    [ ! -e "$repo/.git" ] || fail "the tree holds .git, and git reads it as the top level of no" \
        "repository (git: $(git rev-parse --show-toplevel 2>&1 | head -n 1))"
    step "the two-build runs did not run: the tree is the top level of no repository"
else
    # The base is the ref refs/remotes/origin/main itself. git show-ref --exists, of git 2.43 or
    # later, ends at 2 where no such ref stands, and the stage then takes the first parent; on any
    # other failure of that lookup, or of the read of the ref's id behind it, the command ends with
    # git's own line. An older git ends at 129 on the option, which it does not know, and tells
    # no failed lookup from an absent ref: there a failed read of the id is an absent ref, as it
    # was. git merge-base ends at 1 with no line
    # alone where the two commits have no common commit; on any other failure the command ends
    # with git's own line. A line of the stage names the rule that gave the commit.
    by="the merge base of HEAD and refs/remotes/origin/main"
    ! git rev-parse --verify -q 'HEAD^{commit}' >/dev/null || {
        exists=0
        git show-ref --exists refs/remotes/origin/main 2>"$scratch/base" || exists=$?
        base=$(git show-ref --verify --hash refs/remotes/origin/main 2>>"$scratch/base") ||
            [ "$exists" -eq 2 ] || [ "$exists" -eq 129 ] ||
            fail "git show-ref failed: $(head -n 1 "$scratch/base")"
        [ -z "$base" ] || earlier=$(git merge-base HEAD "$base" 2>"$scratch/merge-base") ||
            { [ $? -eq 1 ] && [ ! -s "$scratch/merge-base" ]; } ||
            fail "git merge-base failed: $(head -n 1 "$scratch/merge-base")"
    }
    [ -n "$earlier" ] && [ "$earlier" != "$(git rev-parse --verify -q 'HEAD^{commit}')" ] || {
        by="the first parent of HEAD"
        earlier=$(git rev-parse --verify -q 'HEAD^1^{commit}') ||
            step "the two-build runs did not run: HEAD has no first parent in this clone"
    }
fi
if [ -n "$earlier" ]; then
    command -v flock >/dev/null || fail "the program flock is not on the PATH"
    tied=(setpriv --pdeathsig KILL)
    "${tied[@]}" true 2>/dev/null ||
        fail "the program setpriv is not on the PATH, or refuses --pdeathsig"
    replay=$CACHE/replay
    step "the earlier build of $earlier, beside HEAD"
    step "the earlier commit is $by"
    # git archive obeys the clone's own attributes file, which can leave a path out of the tree
    # and rewrite a file in it under the commit's id, and each git call that reads attributes
    # opens it. So a file there that holds a byte, or that is no plain file, which an open can
    # wait on, or a symbolic link, behind which a file can come to stand, ends the stage ahead of
    # those calls. git names the file, a linked work tree's too.
    attributes=$(git rev-parse --git-path info/attributes) ||
        fail "git names no attributes file of the clone"
    [ ! -L "$attributes" ] &&
        { [ ! -e "$attributes" ] || { [ -f "$attributes" ] && [ ! -s "$attributes" ]; }; } ||
        fail "the clone's attributes file $attributes holds lines that git archive obeys, or is" \
            "no plain file; no earlier tree is laid under it"
    # A tree that tracks a symbolic link can lead the build out of the commit, so none is built.
    link=$(git ls-tree -r "$earlier" | awk '$1 == "120000" && !n++ { sub(/^[^\t]*\t/, ""); print }') ||
        fail "git lists no tree of $earlier"
    [ -z "$link" ] || fail "the earlier commit $earlier tracks the symbolic link $link"
    ! git diff --quiet "$earlier" HEAD -- src Cargo.toml Cargo.lock ||
        step "the two builds' src, Cargo.toml and Cargo.lock are equal: the case shows the harness alone"
    # A commit whose source reads the variable that the build names its commit in prints that
    # commit behind a + as its version, and the stage holds its copy to it, since a record vouches
    # for no program's bytes; of a commit ahead of that reading it cannot tell the program.
    named=1
    git grep -q -F FACTORY_RUNTIME_COMMIT "$earlier" -- src 2>"$scratch/grep" ||
        { [ $? -eq 1 ] && [ ! -s "$scratch/grep" ] && named=; } ||
        fail "git grep failed on the source of $earlier: $(head -n 1 "$scratch/grep")"
    [ -n "$named" ] || step "the source of $earlier names no commit to its program, so the stage" \
        "cannot tell that program from another commit's"
    # The record of a build: the words of a tree whose paths the stage compared, which no record of
    # an earlier stage begins with, the commit, the machine and the compiler's version line, one
    # line, to which the stage holds the compiler's output as it is printed, by a mark behind it;
    # and on a second line the SHA-256 of the stage's copy of the program. The stage compares the
    # record's file and the mark's with those lines by cmp, byte for byte: a shell's value of a
    # file drops each NUL byte in it and each line's end at its end.
    version=$("$RUSTC" --version && echo .) && [[ $version == ?*$'\n.' ]] &&
        version=${version%??} && [[ $version != *$'\n'* ]] ||
        fail "the compiler's version is not one line in the output of $RUSTC --version"
    record="paths compared: $earlier ${platform##* } $version"
    # The stage names its build's target to cargo itself, the compiler's host, so cargo lays the
    # program under that triple's directory whatever target the caller's variable or
    # configuration file names. The triple is one word, a directory's name below.
    host=$("$RUSTC" -vV 2>/dev/null | sed -n 's/^host: //p') &&
        [[ $host =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] ||
        fail "the compiler names no host in the output of $RUSTC -vV"
    # The record ends with the compiler's host and a digest of the settings that cargo reads for
    # the build's units from the caller's environment: the compiler's flags under each of their
    # four names, its wrappers, the host's linker, whether the build is incremental, and each
    # variable of the profile that cargo build takes, dev; an unset one apart from an empty one.
    # Cargo's configuration files and the variables that a dependency's build script reads, as
    # CC and CFLAGS, are no part of it. The host's name becomes its variables' under the C
    # locale, since another locale's capitals of its letters can be other letters.
    of_host=CARGO_TARGET_$(LC_ALL=C tr 'a-z.-' 'A-Z__' <<<"$host")
    settings=$(for name in RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS \
        "${of_host}_RUSTFLAGS" "${of_host}_LINKER" {,CARGO_BUILD_}RUSTC{,_WORKSPACE}_WRAPPER \
        CARGO{,_BUILD}_INCREMENTAL "${!CARGO_PROFILE_DEV_@}"; do
        [ -z "${!name+set}" ] || printf '%s=%s\0' "$name" "${!name}"
    done | LC_ALL=C sort -z | sha256sum) || fail "the build's settings gave no digest"
    record+=" $host settings ${settings%% *}"
    mkdir -p -- "$CACHE"
    # Each entry of the stage is its own plain directory or file and no link; on any other the
    # command ends with a line that names it, ahead of an open that could wait.
    own() {
        [ ! -L "$1" ] && { [ ! -e "$1" ] || test "$2" "$1"; } ||
            fail "$1 is a symbolic link or no plain ${3:-file}; it is left as it stands"
    }
    own "$replay.lock" -f
    # The lock serializes access to $replay from the mark check through the lay, build, and copy.
    exec {lock}>>"$replay.lock"
    flock -n "$lock" || {
        step "the earlier build waits for the lock of $replay"
        run flock "$lock"
    }
    # A matching $replay/mark identifies an existing directory that the earlier build may reuse.
    mark="factory-runtime check.sh: the earlier build's directory"
    if [ ! -e "$replay" ] && [ ! -L "$replay" ]; then
        made=$(mktemp -d "$replay.XXXXXX") && printf '%s\n' "$mark" >"$made/mark"
        mv -T -- "$made" "$replay"
    fi
    own "$replay" -d directory
    own "$replay/mark" -f
    own "$replay/id" -f
    own "$replay/target" -d directory
    own "$replay/target/replay-walk.lock" -f
    own "$replay/target/debug" -d directory
    own "$replay/target/$host" -d directory
    own "$replay/target/$host/debug" -d directory
    cmp -s -- "$replay/mark" - <<<"$mark" ||
        fail "$replay stands without the mark of the earlier build's directory; it is left as it" \
            "stands"
    program=$replay/target/$host/debug/factory-runtime
    # The stage's own copy of the program, which a later run keeps; cargo's output is a cache alone.
    kept=$replay/factory-runtime
    # names tells whether the stage's copy ends at 0 on the call for its version and prints the
    # earlier commit behind a + there, where the commit's source names it. The copy runs as a job
    # of the command's, tied to its shell, so that an interrupt stops one that does not return.
    # The stage asks it behind a build; a kept copy is held to the bytes that the stage asked.
    names() {
        local said
        [ -n "$named" ] || return 0
        run "${tied[@]}" "$kept" --version >"$scratch/earlier-version" {lock}>&- &&
            said=$(<"$scratch/earlier-version") && [[ $said == *"+$earlier" ]]
    }
    built_at=$(now)
    if [ -f "$kept" ] && [ ! -L "$kept" ] && [ -x "$kept" ] &&
        cmp -s -- "$replay/id" - <<<"$record"$'\n'"$(sha256sum 2>/dev/null <"$kept")"; then
        step "the earlier build of $earlier is kept"
    else
        # The list of mounts is read for the whole of $replay ahead of any removal, so a file
        # system mounted at it or below it, at its target directory as well, loses no entry.
        unmounted "$replay" </proc/self/mountinfo ||
            fail "$replay: nothing was removed, since a file system is mounted at it or below it"
        # $replay/id records the build once its copy stands.
        rm -f -- "$replay/id"
        rm -f -- "$kept" "$program"
        # {lock}>&- closes the lock's descriptor for each child, so the command's shell alone holds
        # the lock and no process the build leaves behind holds it on. Under tied the kernel kills each
        # child when that shell ends, by any signal; a compiler that cargo started is not tied, and
        # what it writes there behind the stage's copy reaches no test, which gets a copy of that copy.
        CARGO_BUILD_BUILD_DIR=$replay/target run "${tied[@]}" cargo clean --locked --manifest-path \
            "$repo/Cargo.toml" --target-dir "$replay/target" --target "$host" \
            --package factory-runtime {lock}>&-
        # The tree and its archive stand in the scratch directory, which the teardown removes, so
        # an archive or an extraction that a killed shell leaves behind writes nothing a later run
        # reads. tar -m gives the laid files the extraction time, because archived commit times can
        # predate the target's artifacts.
        tree=$scratch/earlier-tree
        mkdir -- "$tree"
        # No attributes file of the system's or of the caller's configuration filters the archive,
        # no setting of the caller's converts a line's end in it, the clone's own holds no byte, and
        # the commit's attributes files, which git still reads, leave no path out unseen: a path of both
        # the commit and the laid tree stands twice in the sorted list, by its whole name, with ?
        # for a line feed in it. What the commit's files rewrite in a file is not compared. No program
        # of the compare holds the lock's descriptor.
        GIT_ATTR_NOSYSTEM=1 run "${tied[@]}" git -c core.attributesFile=/dev/null \
            -c core.autocrlf=false -c core.eol=lf archive --format=tar --output="$tree.tar" \
            "$earlier" {lock}>&-
        run "${tied[@]}" tar -xmf "$tree.tar" -C "$tree" {lock}>&-
        rm -f -- "$tree.tar"
        differs=$(exec {lock}>&- && { git ls-tree -r -z --name-only "$earlier" &&
            find "$tree" ! -type d -printf '%P\0'; } | LC_ALL=C sort -z | LC_ALL=C uniq -z -u |
            tr '\n\0' '?\n') || fail "the paths of $earlier and of its tree were not compared"
        [ -z "$differs" ] ||
            fail "the earlier tree is not the commit's at the path ${differs%%$'\n'*}"
        # The variable names the build's commit to it; the head's builds keep the caller's value.
        FACTORY_RUNTIME_COMMIT=$earlier \
            CARGO_BUILD_BUILD_DIR=$replay/target run "${tied[@]}" cargo build --locked --manifest-path \
            "$tree/Cargo.toml" --target-dir "$replay/target" --target "$host" \
            --bin factory-runtime {lock}>&- &&
            [ -f "$program" ] && [ ! -L "$program" ] && [ -x "$program" ] ||
            fail "the earlier build of $earlier failed: its program factory-runtime was not built"
        # The shell copies the program, a plain file that can be started and no link, which the
        # copy would follow, under a temporary name, renames it, and then writes the id.
        partial=$(made "$kept.XXXXXX")
        cp --preserve=mode -- "$program" "$partial"
        mv -T -- "$partial" "$kept"
        partial=
        names || fail "the earlier build of $earlier failed: its program does not print that commit" \
            "as its version and end at 0"
        sum=$(sha256sum <"$kept") || fail "the earlier build's copy $kept gave no digest"
        printf '%s\n' "$record" "$sum" >"$replay/id"
        step "the earlier build of $earlier took $(($(now) - built_at))s"
    fi
    cp -- "$kept" "$scratch/earlier-factory-runtime"
    # The walks belong to the whole check, so a command given calls none.
    if [ $# -eq 0 ]; then
        # The script lays both trees in the scratch directory and builds in the earlier build's own
        # target directory, whose next build cleans the package first. The variables name the
        # stage's settings to its cargo, and no walk's file of the caller's.
        step "the walks of $earlier and of HEAD, each replayed under the other"
        walked=0
        WALK_HOLD=$hold WALK_SOURCE='' WALK_SCRATCH=$scratch/walk WALK_TARGET=$replay/target \
            CARGO_BUILD_TARGET=$host run "${tied[@]}" bash tests/replay_walk/two_builds.sh \
            "$earlier" HEAD 2>"$scratch/walk.log" {lock}>&- || walked=$?
        cause=$(tail -n 1 -- "$scratch/walk.log")
        case $walked in
        0) ;;
        1) fail "the walks of the two builds were refused, as the lines above say" ;;
        3) step "the walk of two builds did not run: $cause" ;;
        *)
            # The script can have found that this clone lays another tree than the commit's, so the
            # next run builds the earlier program anew.
            rm -f -- "$replay/id"
            fail_log 1 "$scratch/walk.log" "the walk of two builds failed: $cause"
            ;;
        esac
    fi
    exec {lock}>&-
fi

# 7. A cluster in the scratch directory, with a user and a password made for the run.
# Shell tracing would print the password in the lines below.
set +o xtrace
STACK_POSTGRES_USER=check
STACK_POSTGRES_PASSWORD=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
run initdb -D "$scratch/cluster" -U "$STACK_POSTGRES_USER" --auth=scram-sha-256 --encoding=UTF8 \
    --no-locale --no-sync --pwfile=<(printf '%s\n' "$STACK_POSTGRES_PASSWORD") \
    >"$scratch/initdb.log" 2>&1 || fail_log $? "$scratch/initdb.log" "initdb failed"
cat >>"$scratch/cluster/postgresql.conf" <<CONF
listen_addresses = '127.0.0.1'
port = $STACK_POSTGRES_PORT
unix_socket_directories = '$scratch'
CONF
cluster=$(cd "$scratch/cluster" && pwd -P)
run pg_ctl -D "$cluster" -l "$scratch/cluster.log" -w -t 60 start >/dev/null ||
    fail_log $? "$scratch/cluster.log" "the cluster did not start"

# 8. The schema of each store, by the archive's own tool, under the names that
# stack/temporal.yaml reads from the environment.
step "the schema"
schema() {
    local database=$1 name=$2 command
    for command in create-database "setup-schema -v 0.0" "update-schema -s $name"; do
        # shellcheck disable=SC2086 # each command splits into its words
        SQL_PASSWORD=$STACK_POSTGRES_PASSWORD run "$scratch/temporal-sql-tool" --endpoint 127.0.0.1 \
            --port "$STACK_POSTGRES_PORT" --user "$STACK_POSTGRES_USER" --plugin postgres12 \
            --database "$database" $command >>"$scratch/schema.log" 2>&1 ||
            fail_log $? "$scratch/schema.log" "the schema tool failed: $command on $database"
    done
}
STACK_DATABASE=temporal
STACK_VISIBILITY_DATABASE=temporal_visibility
schema "$STACK_DATABASE" postgresql/v12/temporal
schema "$STACK_VISIBILITY_DATABASE" postgresql/v12/visibility

# 9. The server, on stack/temporal.yaml, which takes every port, the user and the password from
# the environment, so the password stands in no file. LOCALHOST_IP holds the listeners that
# bindOnLocalHost places to the loopback address, whatever the caller's environment sets.
step "the server"
# The server reads its dynamic configuration, a file of the tree, at the path this variable holds.
# shellcheck disable=SC2034 # start_server exports it by its prefix, with every name of STACK_
STACK_DYNAMIC_CONFIG=$repo/stack/dynamic.yaml
names=$(grep -o 'env "[A-Za-z0-9_]*"' stack/temporal.yaml) || fail "stack/temporal.yaml reads no variable"
while read -r _ name; do
    name=${name//\"/}
    [[ $name == STACK_* && -n ${!name:-} ]] ||
        fail "stack/temporal.yaml reads $name, which check.sh does not set"
done <<<"$names"
start_server() {
    # exec preserves the background job's process id, so server_pid identifies temporal-server.
    # temporal-server resolves relative output paths from $scratch.
    cd "$scratch"
    export LOCALHOST_IP=127.0.0.1 "${!STACK_@}"
    exec "$scratch/temporal-server" --config-file "$repo/stack/temporal.yaml" --allow-no-auth \
        start >"$scratch/server.log" 2>&1
}
spawn server_pid start_server
server_listens() {
    local inode
    inode=$(awk -v address="$(printf '0100007F:%04X' "$1")" \
        '$2 == address && $4 == "0A" { print $10; exit }' /proc/net/tcp)
    [ -n "$inode" ] &&
        [ -n "$(find "/proc/$server_pid/fd" -lname "socket:\[$inode\]" -print -quit 2>/dev/null)" ]
}
frontend_serves() {
    curl --disable --silent --fail --noproxy '*' --max-time 2 --output /dev/null \
        "http://127.0.0.1:$STACK_FRONTEND_HTTP_PORT/api/v1/system-info"
}
# server_ended waits for the server and ends the command above 0 with its log's last lines.
server_ended() {
    local server_status=0
    wait "$server_pid" || server_status=$?
    server_pid=
    fail_log $((server_status ? server_status : 1)) "$scratch/server.log" "the server ended"
}
# http_held ends the command at once where the HTTP port answered and the server, which runs,
# holds no listener on it, as server_listens holds the frontend's port: the registration of step
# 10 would reach another process there. It is asked behind the wait, and behind the
# registration's answer, so that no line is printed where the port changed hands in between.
http_held() {
    server_listens "$STACK_FRONTEND_HTTP_PORT" && return
    running "$server_pid" "$server_pid_start" || server_ended
    fail_log 1 "$scratch/server.log" \
        "the port $STACK_FRONTEND_HTTP_PORT answers, and the server holds no listener on it"
}
# A probe that succeeds behind the deadline ends as a frontend that did not serve.
deadline=$(($(now_hundredths) + FRONTEND_WAIT_SECONDS * 100))
until server_listens "$STACK_FRONTEND_PORT" && frontend_serves &&
    [ "$(now_hundredths)" -lt "$deadline" ]; do
    running "$server_pid" "$server_pid_start" || server_ended
    [ "$(now_hundredths)" -lt "$deadline" ] ||
        fail_log 1 "$scratch/server.log" "the frontend did not serve in ${FRONTEND_WAIT_SECONDS}s"
    sleep 0.5
done
http_held

# 10. With the word `stack`: the namespace of the README's example, registered by one call on the
# frontend's HTTP port, since no command of the runtime registers one; then the line for another
# shell, the one line on the standard output, and the wait for the server. The branch ends the
# command: a HUP, INT or TERM ends the wait, and the cleanup stops and removes the stack; a server
# that ends by itself ends the command above 0.
if [ -n "$serve" ]; then
    step "the namespace $SERVE_NAMESPACE"
    body="{\"namespace\":\"$SERVE_NAMESPACE\",\"workflowExecutionRetentionPeriod\":\"$SERVE_RETENTION\"}"
    run curl --disable --silent --show-error --noproxy '*' --max-time 30 --output /dev/null \
        --write-out '%{http_code}' --header 'Content-Type: application/json' --data "$body" \
        "http://127.0.0.1:$STACK_FRONTEND_HTTP_PORT/api/v1/namespaces" >"$scratch/registered" ||
        fail_log $? "$scratch/server.log" "the namespace $SERVE_NAMESPACE was not registered"
    # A status of the 200s alone registers it; a redirect or a refusal does not.
    answered=$(<"$scratch/registered")
    [[ $answered == 2[0-9][0-9] ]] || fail_log 1 "$scratch/server.log" \
        "the namespace $SERVE_NAMESPACE was not registered: the frontend answered $answered"
    http_held
    step "the stack serves until an interrupt, which stops and removes it; in another shell:"
    echo "export TEMPORAL_ADDRESS=127.0.0.1:$STACK_FRONTEND_PORT TEMPORAL_NAMESPACE=$SERVE_NAMESPACE"
    server_ended
fi

# 11. Every test marked #[ignore], on the stack, with the earlier build's program where one was
# built. --no-fail-fast, an option of cargo's own, has it run each test binary behind one that
# failed, and end above 0 all the same. Given arguments, the script runs them as one
# command in their place, with that program, the server's process id and the cluster's
# directory, and with the
# scratch directory as the command's TMPDIR, so the teardown removes its files also behind an
# interrupt. Step 12 reads the count of arguments given, which the set below changes.
given=$#
if [ $# -eq 0 ]; then
    set -- cargo test --workspace --all-features --locked --no-fail-fast -- --ignored --show-output
    what="the ignored tests" during="the tests"
    export TMPDIR=$tests
else
    # The command's own words stand in no line of the script's.
    what="the command given" during=$what
    export TMPDIR=$scratch
fi
[ -z "$earlier" ] || export FACTORY_RUNTIME_REPLAY_PROGRAM=$scratch/earlier-factory-runtime
# With them stands what a case needs for a server of its own: the directory of the archive's two
# programs, the first of its nine ports, and the cluster's port, user and password.
step "$what on 127.0.0.1:$STACK_FRONTEND_PORT, namespace $NAMESPACE"
TEMPORAL_ADDRESS=127.0.0.1:$STACK_FRONTEND_PORT TEMPORAL_NAMESPACE=$NAMESPACE \
    FACTORY_RUNTIME_SERVER_PID=$server_pid FACTORY_RUNTIME_CLUSTER=$cluster \
    FACTORY_RUNTIME_SERVER_PROGRAMS=$scratch FACTORY_RUNTIME_SERVER_PORTS=$TESTS_PORT_1 \
    STACK_POSTGRES_PORT=$STACK_POSTGRES_PORT STACK_POSTGRES_USER=$STACK_POSTGRES_USER \
    STACK_POSTGRES_PASSWORD=$STACK_POSTGRES_PASSWORD \
    run "$@" || fail_log $? "$scratch/server.log" "$what failed"
running "$server_pid" "$server_pid_start" ||
    fail_log 1 "$scratch/server.log" "the server ended during $during"

# 12. The outage's case, alone on the same stack, since a stopped database fails whichever case
# runs beside it. The case stops and starts the cluster as step 7 and the cleanup do, by the
# cluster's directory and the log of its start, and passes over itself where they are not set.
# Given arguments, the command of step 11 runs in this step's place as well.
if [ "$given" -eq 0 ]; then
    step "the outage's case alone on the stack"
    TEMPORAL_ADDRESS=127.0.0.1:$STACK_FRONTEND_PORT TEMPORAL_NAMESPACE=$NAMESPACE TMPDIR=$tests \
        STACK_CLUSTER=$cluster STACK_CLUSTER_LOG=$scratch/cluster.log \
        run cargo test --workspace --all-features --locked --test stack_update -- --ignored \
        --exact --show-output \
        outage::an_outage_of_the_database_over_an_ending_applier_is_read_and_completes_once ||
        fail_log $? "$scratch/server.log" "the outage's case failed"
    running "$server_pid" "$server_pid_start" ||
        fail_log 1 "$scratch/server.log" "the server ended during the outage"
fi
step "passed"
