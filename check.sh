#!/usr/bin/env bash
# The one command: runs the README's three checks, holds the tree's pins to docs/VERSIONS.md,
# starts the pinned Temporal server on a PostgreSQL cluster of its own as processes of the caller,
# runs every test marked #[ignore] on them, and stops and removes what it started, also behind a
# failed step or an interrupt. Its status is that of its first failed step.
set -euo pipefail

# The pins. docs/VERSIONS.md names each one; the toolchain's pin is in rust-toolchain.toml and the
# SDK's in Cargo.lock.
TEMPORAL_VERSION=1.32.4
TEMPORAL_SHA256_LINUX_ARM64=d6888a596f677a4b73bdba975a696c3f94a83d8254e5f92b0d760d5c3d9b5715
TEMPORAL_SHA256_LINUX_AMD64=ea538f63d02a457e00780411768fd0eedaef4077b8c232db2293c7ce6b8250d4
POSTGRES_MAJOR=17

# Working values: how long the server's frontend may take to listen, and the server to stop.
FRONTEND_WAIT_SECONDS=120
STOP_WAIT_SECONDS=30

PORT_BASE=${FACTORY_RUNTIME_PORT_BASE:-17230}
PORT_COUNT=12
CACHE=${FACTORY_RUNTIME_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/factory-runtime}
NAMESPACE=factory-runtime-check

cd "$(dirname "$0")"
repo=$(pwd)
# The STACK_ variables are the command's own, and only the server's environment holds them.
unset "${!STACK_@}"

fail() {
    echo "check.sh: $*" >&2
    exit 1
}

step() {
    echo "check.sh: $*" >&2
}

# What the command started, for the cleanup: nothing until each is set.
scratch=
partial=
cluster=
server_pid=

cleanup() {
    if [ -n "$server_pid" ]; then
        kill -TERM "$server_pid" 2>/dev/null || true
        local deadline=$((SECONDS + STOP_WAIT_SECONDS))
        while kill -0 "$server_pid" 2>/dev/null && [ "$SECONDS" -lt "$deadline" ]; do
            sleep 0.5
        done
        kill -KILL "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    if [ -n "$cluster" ] && [ -f "$cluster/postmaster.pid" ]; then
        pg_ctl -D "$cluster" -m fast -w stop >/dev/null 2>&1 ||
            pg_ctl -D "$cluster" -m immediate -w stop >/dev/null 2>&1 || true
        if [ -f "$cluster/postmaster.pid" ]; then
            echo "check.sh: the cluster in $cluster did not stop; its directory stays" >&2
            scratch=
            [ "$status" -ne 0 ] || status=1
        fi
    fi
    if ! rm -rf "$partial" "$scratch"; then
        echo "check.sh: ${scratch:-$partial} was not removed" >&2
        [ "$status" -ne 0 ] || status=1
    fi
}

# The cleanup runs once, on every exit, and a second interrupt does not cut it short. Behind an
# interrupt the command ends by the same signal, so a caller's loop stops as well.
on_exit() {
    status=$?
    trap - EXIT
    trap "" INT TERM
    cleanup
    case $status in
    130) trap - INT && kill -s INT $$ ;;
    143) trap - TERM && kill -s TERM $$ ;;
    esac
    exit "$status"
}
trap on_exit EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Prints a log's last lines with the run's password masked, and ends the command. The password
# reaches awk through its environment, which no other user of the host can read.
fail_log() {
    echo "check.sh: the last lines of $(basename "$1"):" >&2
    tail -n 40 "$1" | PASSWORD=${STACK_POSTGRES_PASSWORD:-} \
        awk 'ENVIRON["PASSWORD"] != "" { gsub(ENVIRON["PASSWORD"], "<password>") } 1' >&2
    shift
    fail "$@"
}

# 1. Each pin of the tree stands in docs/VERSIONS.md, between backquotes. This step comes first,
# since the three checks run on the toolchain and the lock file that two of the pins name.
step "the pins against docs/VERSIONS.md"
rust_channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
[ -n "$rust_channel" ] || fail "rust-toolchain.toml names no channel in the form channel = \"...\""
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
    "rust $rust_channel" \
    "temporal-server $TEMPORAL_VERSION" \
    "temporalio-sdk $sdk_version" \
    "temporalio-client $client_version" \
    "postgresql $POSTGRES_MAJOR"; do
    grep -qF -- "\`$pin\`" docs/VERSIONS.md || fail "the pin '$pin' is not in docs/VERSIONS.md"
done
for pin in "linux_arm64 $TEMPORAL_SHA256_LINUX_ARM64" "linux_amd64 $TEMPORAL_SHA256_LINUX_AMD64"; do
    grep -qF -- "${pin% *} \`${pin#* }\`" docs/VERSIONS.md ||
        fail "the pin '$pin' is not in docs/VERSIONS.md"
done
"${RUSTC:-rustc}" --version | grep -qF "rustc $rust_channel " ||
    fail "the toolchain in use is $("${RUSTC:-rustc}" --version), where the pin is $rust_channel"

# 2. The three checks.
step "the three checks"
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked

# 3. The prerequisites.
step "the prerequisites"
for program in initdb pg_ctl postgres curl tar gzip sha256sum awk; do
    command -v "$program" >/dev/null || fail "the program $program is not on the PATH"
done
for program in initdb pg_ctl postgres; do
    major=$("$program" --version | sed -n 's/^.* (PostgreSQL) \([0-9]*\).*$/\1/p')
    [ "$major" = "$POSTGRES_MAJOR" ] ||
        fail "$program is of PostgreSQL ${major:-unknown}, where the pin is $POSTGRES_MAJOR"
done
# initdb --show prints its settings to its error stream and creates nothing.
share=$(initdb --show -D /nonexistent 2>&1 >/dev/null | sed -n 's/^share_path=//p')
[ -f "$share/extension/btree_gin.control" ] ||
    fail "the PostgreSQL extension btree_gin is not installed under $share/extension"

# 4. The ports: the base plus a fixed offset for each listener, each free before any start. The
# names are those that stack/temporal.yaml reads.
step "the ports from $PORT_BASE"
case $PORT_BASE in
'' | *[!0-9]*) fail "FACTORY_RUNTIME_PORT_BASE is not a port number: $PORT_BASE" ;;
esac
PORT_BASE=$((10#$PORT_BASE))
[ "$PORT_BASE" -ge 1024 ] && [ $((PORT_BASE + PORT_COUNT - 1)) -le 65535 ] ||
    fail "FACTORY_RUNTIME_PORT_BASE leaves its $PORT_COUNT ports outside 1024 to 65535: $PORT_BASE"
STACK_POSTGRES_PORT=$PORT_BASE
STACK_FRONTEND_PORT=$((PORT_BASE + 1))
STACK_FRONTEND_MEMBERSHIP_PORT=$((PORT_BASE + 2))
STACK_FRONTEND_HTTP_PORT=$((PORT_BASE + 3))
STACK_HISTORY_PORT=$((PORT_BASE + 4))
STACK_HISTORY_MEMBERSHIP_PORT=$((PORT_BASE + 5))
STACK_MATCHING_PORT=$((PORT_BASE + 6))
STACK_MATCHING_MEMBERSHIP_PORT=$((PORT_BASE + 7))
STACK_WORKER_PORT=$((PORT_BASE + 8))
STACK_WORKER_MEMBERSHIP_PORT=$((PORT_BASE + 9))
STACK_PPROF_PORT=$((PORT_BASE + 10))
STACK_METRICS_PORT=$((PORT_BASE + 11))
listening() {
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}
for port in $(seq "$PORT_BASE" $((PORT_BASE + PORT_COUNT - 1))); do
    if listening "$port"; then
        fail "the port $port is taken"
    fi
done

# 5. The server's archive for this platform, held to its sha256 on every run.
case "$(uname -s)/$(uname -m)" in
Linux/aarch64 | Linux/arm64) arch=arm64 sum=$TEMPORAL_SHA256_LINUX_ARM64 ;;
Linux/x86_64 | Linux/amd64) arch=amd64 sum=$TEMPORAL_SHA256_LINUX_AMD64 ;;
*) fail "the platform $(uname -s)/$(uname -m) has no pinned archive" ;;
esac
archive_name=temporal_${TEMPORAL_VERSION}_linux_${arch}.tar.gz
archive=$CACHE/$archive_name
mkdir -p "$CACHE"
if [ ! -f "$archive" ]; then
    step "fetching $archive_name"
    partial=$(mktemp "$archive.XXXXXX")
    curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
        --connect-timeout 30 --max-time 900 --output "$partial" \
        "https://github.com/temporalio/temporal/releases/download/v$TEMPORAL_VERSION/$archive_name"
    echo "$sum  $partial" | sha256sum --check --status ||
        fail "the fetched $archive_name is not at its pinned sha256; it is removed"
    mv "$partial" "$archive"
    partial=
fi
if ! echo "$sum  $archive" | sha256sum --check --status; then
    rm -f "$archive"
    fail "the archive $archive_name is not at its pinned sha256; it is removed"
fi

# 6. A scratch directory, and in it a cluster with a user and a password made for the run.
scratch=$(mktemp -d "${TMPDIR:-/tmp}/factory-runtime-check.XXXXXX")
step "the stack in $scratch"
tar -xzf "$archive" -C "$scratch" temporal-server temporal-sql-tool
cluster=$scratch/cluster
STACK_POSTGRES_USER=check
STACK_POSTGRES_PASSWORD=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
initdb -D "$cluster" -U "$STACK_POSTGRES_USER" --auth=scram-sha-256 --encoding=UTF8 --no-locale \
    --no-sync --pwfile=<(printf '%s\n' "$STACK_POSTGRES_PASSWORD") >"$scratch/initdb.log" 2>&1 ||
    fail_log "$scratch/initdb.log" "initdb failed"
cat >>"$cluster/postgresql.conf" <<CONF
listen_addresses = '127.0.0.1'
port = $STACK_POSTGRES_PORT
unix_socket_directories = '$scratch'
CONF
pg_ctl -D "$cluster" -l "$scratch/cluster.log" -w -t 60 start >/dev/null ||
    fail_log "$scratch/cluster.log" "the cluster did not start"

# 7. The schema of each store, by the archive's own tool. The databases' names are those that
# stack/temporal.yaml names.
step "the schema"
schema() {
    local database=$1 name=$2 command
    for command in create-database "setup-schema -v 0.0" "update-schema -s $name"; do
        # shellcheck disable=SC2086 # each command splits into its words
        SQL_PASSWORD=$STACK_POSTGRES_PASSWORD "$scratch/temporal-sql-tool" --endpoint 127.0.0.1 \
            --port "$STACK_POSTGRES_PORT" --user "$STACK_POSTGRES_USER" --plugin postgres12 \
            --database "$database" $command >>"$scratch/schema.log" 2>&1 ||
            fail_log "$scratch/schema.log" "the schema tool failed: $command on $database"
    done
}
schema temporal postgresql/v12/temporal
schema temporal_visibility postgresql/v12/visibility

# 8. The server, on stack/temporal.yaml, which takes every port, the user and the password from
# the environment, so the password stands in no file. LOCALHOST_IP holds the listeners that
# bindOnLocalHost places to the loopback address, whatever the caller's environment sets.
step "the server"
template_names=$(grep -o 'env "[A-Z0-9_]*"' stack/temporal.yaml | sed 's/env "\(.*\)"/\1/')
for name in $(echo "$template_names" | sort -u); do
    [ -n "${!name:-}" ] || fail "stack/temporal.yaml reads $name, which check.sh does not set"
done
(
    # exec keeps the subshell's process id, $!, as the server's own, which the cleanup stops. The
    # server starts in the scratch directory, so anything it writes there goes with it.
    cd "$scratch"
    export LOCALHOST_IP=127.0.0.1 "${!STACK_@}"
    exec "$scratch/temporal-server" --config-file "$repo/stack/temporal.yaml" --allow-no-auth \
        start >"$scratch/server.log" 2>&1
) &
server_pid=$!
deadline=$((SECONDS + FRONTEND_WAIT_SECONDS))
until listening "$STACK_FRONTEND_PORT"; do
    kill -0 "$server_pid" 2>/dev/null || fail_log "$scratch/server.log" "the server ended"
    [ "$SECONDS" -lt "$deadline" ] ||
        fail_log "$scratch/server.log" "the frontend did not listen in ${FRONTEND_WAIT_SECONDS}s"
    sleep 0.5
done

# 9. Every test marked #[ignore], on the stack.
step "the ignored tests on 127.0.0.1:$STACK_FRONTEND_PORT, namespace $NAMESPACE"
TEMPORAL_ADDRESS=127.0.0.1:$STACK_FRONTEND_PORT TEMPORAL_NAMESPACE=$NAMESPACE \
    cargo test --workspace --all-features --locked -- --ignored
step "passed"
