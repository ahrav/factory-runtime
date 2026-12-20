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

# A working value: how long the server's frontend may take to listen.
FRONTEND_WAIT_SECONDS=120

PORT_BASE=${FACTORY_RUNTIME_PORT_BASE:-17230}
CACHE=${FACTORY_RUNTIME_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/factory-runtime}
NAMESPACE=factory-runtime-check

cd "$(dirname "$0")"
repo=$(pwd)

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
password=

cleanup() {
    if [ -n "$server_pid" ]; then
        kill -TERM "$server_pid" 2>/dev/null || true
        for _ in $(seq 1 60); do
            kill -0 "$server_pid" 2>/dev/null || break
            sleep 0.5
        done
        kill -KILL "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    if [ -n "$cluster" ] && [ -f "$cluster/postmaster.pid" ]; then
        pg_ctl -D "$cluster" -m fast -w stop >/dev/null 2>&1 || true
    fi
    if [ -n "$partial" ]; then
        rm -f "$partial"
    fi
    if [ -n "$scratch" ]; then
        rm -rf "$scratch"
    fi
}

# The cleanup runs once, on every exit, and a second interrupt does not cut it short.
trap 'status=$?; trap - EXIT; trap "" INT TERM; cleanup; exit "$status"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Prints a log's last lines with the run's password masked.
show_log() {
    echo "check.sh: the last lines of $(basename "$1"):" >&2
    if [ -n "$password" ]; then
        tail -n 40 "$1" | sed "s/$password/<password>/g" >&2
    else
        tail -n 40 "$1" >&2
    fi
}

# 1. Each pin of the tree stands in docs/VERSIONS.md, between backquotes. This step comes first,
# since the three checks run on the toolchain and the lock file that two of the pins name.
step "the pins against docs/VERSIONS.md"
rust_channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
lock_version() {
    awk -v name="$1" '$0 == "name = \"" name "\"" { getline; gsub(/^version = "|"$/, ""); print }' \
        Cargo.lock
}
for pin in \
    "rust $rust_channel" \
    "temporal-server $TEMPORAL_VERSION" \
    "temporalio-sdk $(lock_version temporalio-sdk)" \
    "temporalio-client $(lock_version temporalio-client)" \
    "postgresql $POSTGRES_MAJOR" \
    "$TEMPORAL_SHA256_LINUX_ARM64" \
    "$TEMPORAL_SHA256_LINUX_AMD64"; do
    grep -qF -- "\`$pin\`" docs/VERSIONS.md || fail "the pin '$pin' is not in docs/VERSIONS.md"
done

# 2. The three checks.
step "the three checks"
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked

# 3. The prerequisites.
step "the prerequisites"
for program in initdb pg_ctl postgres curl tar sha256sum; do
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

# 4. The ports: the base plus a fixed offset for each listener, each free before any start.
step "the ports from $PORT_BASE"
case $PORT_BASE in
'' | *[!0-9]*) fail "FACTORY_RUNTIME_PORT_BASE is not a port number: $PORT_BASE" ;;
esac
PORT_BASE=$((10#$PORT_BASE))
[ "$PORT_BASE" -ge 1024 ] && [ "$PORT_BASE" -le 65524 ] ||
    fail "FACTORY_RUNTIME_PORT_BASE is outside 1024 to 65524: $PORT_BASE"
port_postgres=$PORT_BASE
port_frontend=$((PORT_BASE + 1))
port_frontend_membership=$((PORT_BASE + 2))
port_frontend_http=$((PORT_BASE + 3))
port_history=$((PORT_BASE + 4))
port_history_membership=$((PORT_BASE + 5))
port_matching=$((PORT_BASE + 6))
port_matching_membership=$((PORT_BASE + 7))
port_worker=$((PORT_BASE + 8))
port_worker_membership=$((PORT_BASE + 9))
port_pprof=$((PORT_BASE + 10))
port_metrics=$((PORT_BASE + 11))
listening() {
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}
for port in $(seq "$PORT_BASE" "$port_metrics"); do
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
        --output "$partial" \
        "https://github.com/temporalio/temporal/releases/download/v$TEMPORAL_VERSION/$archive_name"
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
user=check
password=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
initdb -D "$cluster" -U "$user" --pwfile=<(printf '%s\n' "$password") --auth=scram-sha-256 \
    --encoding=UTF8 --no-locale --no-sync >"$scratch/initdb.log" 2>&1 ||
    { show_log "$scratch/initdb.log"; fail "initdb failed"; }
cat >>"$cluster/postgresql.conf" <<CONF
listen_addresses = '127.0.0.1'
port = $port_postgres
unix_socket_directories = '$scratch'
CONF
pg_ctl -D "$cluster" -l "$scratch/cluster.log" -w -t 60 start >/dev/null ||
    { show_log "$scratch/cluster.log"; fail "the cluster did not start"; }

# 7. The schema, by the archive's own tool.
step "the schema"
sql_tool() {
    SQL_PASSWORD=$password "$scratch/temporal-sql-tool" --endpoint 127.0.0.1 \
        --port "$port_postgres" --user "$user" --plugin postgres12 "$@" \
        >>"$scratch/schema.log" 2>&1 || { show_log "$scratch/schema.log"; fail "the schema tool failed: $*"; }
}
for store in temporal:postgresql/v12/temporal temporal_visibility:postgresql/v12/visibility; do
    database=${store%%:*}
    sql_tool --database "$database" create-database
    sql_tool --database "$database" setup-schema -v 0.0
    sql_tool --database "$database" update-schema -s "${store#*:}"
done

# 8. The server, on stack/temporal.yaml, which reads the run's values from its environment.
step "the server"
(
    cd "$scratch"
    export STACK_POSTGRES_PORT=$port_postgres STACK_POSTGRES_USER=$user \
        STACK_POSTGRES_PASSWORD=$password \
        STACK_FRONTEND_PORT=$port_frontend STACK_FRONTEND_MEMBERSHIP_PORT=$port_frontend_membership \
        STACK_FRONTEND_HTTP_PORT=$port_frontend_http \
        STACK_HISTORY_PORT=$port_history STACK_HISTORY_MEMBERSHIP_PORT=$port_history_membership \
        STACK_MATCHING_PORT=$port_matching STACK_MATCHING_MEMBERSHIP_PORT=$port_matching_membership \
        STACK_WORKER_PORT=$port_worker STACK_WORKER_MEMBERSHIP_PORT=$port_worker_membership \
        STACK_PPROF_PORT=$port_pprof STACK_METRICS_PORT=$port_metrics
    exec "$scratch/temporal-server" --config-file "$repo/stack/temporal.yaml" --allow-no-auth \
        start >"$scratch/server.log" 2>&1
) &
server_pid=$!
waited=0
until listening "$port_frontend"; do
    kill -0 "$server_pid" 2>/dev/null || { show_log "$scratch/server.log"; fail "the server ended"; }
    [ "$waited" -lt $((FRONTEND_WAIT_SECONDS * 2)) ] ||
        { show_log "$scratch/server.log"; fail "the frontend did not listen within ${FRONTEND_WAIT_SECONDS}s"; }
    sleep 0.5
    waited=$((waited + 1))
done

# 9. Every test marked #[ignore], on the stack.
step "the ignored tests on 127.0.0.1:$port_frontend, namespace $NAMESPACE"
TEMPORAL_ADDRESS=127.0.0.1:$port_frontend TEMPORAL_NAMESPACE=$NAMESPACE \
    cargo test --workspace --all-features --locked -- --ignored
step "passed"
