#!/usr/bin/env bash
# A Temporal server that lasts, on a PostgreSQL cluster of its own, for one host and one login. It
# takes the pins of ./check.sh and the two files stack/temporal.yaml and stack/dynamic.yaml, and it
# keeps everything in one directory, which each command names.
#
#     stack/keep.sh init DIR [PORT_BASE]  make the directory once: programs, cluster, password, settings
#     stack/keep.sh postgres DIR          run the database in the foreground, for a service manager
#     stack/keep.sh server DIR            bring the schema up to the pin, run the server in the foreground
#     stack/keep.sh namespace DIR NAME [DAYS]  register a namespace, which keeps a closed update DAYS (30)
#     stack/keep.sh dump DIR FILE         write both databases to FILE, whole or not at all
#     stack/keep.sh load DIR FILE         read a dump into a directory that no server has started on
#     stack/keep.sh env DIR NAME          print the two variables of the runtime's commands, and the HTTP address
#
# A service takes the lines of `env` as its environment file, in the form a service manager reads.
# A shell takes them for the commands it starts by the line below. Where `env` fails, that line sets
# none of them and ends at status 1, which ends a shell under `set -e` as well:
#     lines=$(stack/keep.sh env DIR NAME) && { set -a; eval "$lines"; set +a; } || false
#
# `init` refuses a directory that stands. It lays copies of the programs and of the two files, so the
# server that runs stays as it is while the tree moves on; a new pin is a new directory, with the
# histories brought over by `dump` and `load`. It takes the server's archive from the cache of
# ./check.sh and lays one that it fetched there. `namespace` waits for the server, and a namespace
# that stands stays as it is. Every listener stands on the loopback address. The
# password stands in one file at mode 600. The cluster syncs its writes, as PostgreSQL does by default.
# `initdb`, `pg_ctl`, `postgres`, `pg_isready`, `pg_dumpall` and `psql` of the pinned major come from
# the PATH.
set -euo pipefail
umask 077
fail() {
    echo "keep.sh: $*" >&2
    exit 1
}
usage() {
    sed -n '6,12s/^# *//p' "$0" >&2
    exit 2
}
# The names that stack/temporal.yaml reads, each at its offset from the base, in the order of check.sh.
PORTS=(STACK_POSTGRES_PORT STACK_FRONTEND_PORT STACK_FRONTEND_MEMBERSHIP_PORT STACK_FRONTEND_HTTP_PORT
    STACK_HISTORY_PORT STACK_HISTORY_MEMBERSHIP_PORT STACK_MATCHING_PORT STACK_MATCHING_MEMBERSHIP_PORT
    STACK_WORKER_PORT STACK_WORKER_MEMBERSHIP_PORT)
WAIT_SECONDS=60

[ "$#" -ge 2 ] || usage
command=$1 given=$2
shift 2

# Reads the settings of a directory that `init` made, and its password, into the environment that the
# server and the clients of the database read. No line prints the password.
settings() {
    dir=$(cd -- "$given" 2>/dev/null && pwd -P) && [ -f "$dir/settings" ] ||
        fail "$given is no directory that init made"
    set -a
    # shellcheck disable=SC1091 # init wrote it
    . "$dir/settings"
    STACK_POSTGRES_PASSWORD=$(<"$dir/password")
    STACK_DYNAMIC_CONFIG=$dir/dynamic.yaml
    LOCALHOST_IP=127.0.0.1
    PGPASSWORD=$STACK_POSTGRES_PASSWORD SQL_PASSWORD=$STACK_POSTGRES_PASSWORD
    set +a
}
sql() {
    "$dir/bin/temporal-sql-tool" --endpoint 127.0.0.1 --port "$STACK_POSTGRES_PORT" \
        --user "$STACK_POSTGRES_USER" --plugin postgres12 --database "$@"
}
database_serves() {
    local deadline=$((SECONDS + WAIT_SECONDS))
    until pg_isready -q -h 127.0.0.1 -p "$STACK_POSTGRES_PORT"; do
        [ "$SECONDS" -lt "$deadline" ] || fail "the database did not serve in ${WAIT_SECONDS}s"
        sleep 0.5
    done
}
# Waits as database_serves does, for the server's answer on its HTTP port.
server_serves() {
    local deadline=$((SECONDS + WAIT_SECONDS))
    until curl --disable --silent --fail --noproxy '*' --max-time 2 --output /dev/null \
        "http://127.0.0.1:$STACK_FRONTEND_HTTP_PORT/api/v1/system-info"; do
        [ "$SECONDS" -lt "$deadline" ] ||
            fail "the server did not answer on the port $STACK_FRONTEND_HTTP_PORT in ${WAIT_SECONDS}s"
        sleep 0.5
    done
}

case $command:$# in
init:0 | init:1)
    base=${1:-7230}
    case $base in '' | *[!0-9]*) fail "PORT_BASE is a number: $base" ;; 0?*) fail "PORT_BASE has no leading zero: $base" ;; esac
    [ "$base" -ge 1024 ] && [ $((base + ${#PORTS[@]} - 1)) -le 32767 ] ||
        fail "PORT_BASE leaves its ${#PORTS[@]} ports outside 1024 to 32767: $base"
    tree=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
    [ ! -e "$given" ] && [ ! -L "$given" ] || fail "$given stands; init makes a new directory"
    # check.sh holds the pins, and no other place does.
    pin() { sed -n "s/^$1=\([0-9a-f.]*\)\$/\1/p" "$tree/check.sh"; }
    version=$(pin TEMPORAL_VERSION) major=$(pin POSTGRES_MAJOR)
    case $(uname -m) in
    aarch64 | arm64) arch=arm64 sum=$(pin TEMPORAL_SHA256_LINUX_ARM64) ;;
    x86_64 | amd64) arch=amd64 sum=$(pin TEMPORAL_SHA256_LINUX_AMD64) ;;
    *) fail "the platform $(uname -m) has no pinned archive" ;;
    esac
    [ -n "$version" ] && [ -n "$major" ] && [ -n "$sum" ] || fail "check.sh states no pin"
    case $(postgres --version) in
    *" $major."*) ;;
    *) fail "the PATH's postgres is $(postgres --version), and the pin is the major $major" ;;
    esac
    # The directory takes its name once it is whole, so a run that ends early leaves none of that name.
    mkdir -p -- "$(dirname -- "$given")"
    made=$(mktemp -d "$given.XXXXXX")
    partial=
    trap 'rm -rf -- "$made" "$partial"' EXIT
    mkdir "$made/bin"
    name=temporal_${version}_linux_$arch.tar.gz
    kept=${FACTORY_RUNTIME_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/factory-runtime}/$name
    from=
    if [ -f "$kept" ]; then
        cp -- "$kept" "$made/archive"
        from=": it is the copy of the cache's entry $kept, which init leaves; remove that entry"
    else
        curl --disable --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
            --connect-timeout 30 --max-time 900 --output "$made/archive" \
            "https://github.com/temporalio/temporal/releases/download/v$version/$name"
    fi
    echo "$sum  $made/archive" | sha256sum --check --quiet || fail "$name is not at its pinned sha256$from"
    # A fetched archive goes into the cache behind its check, as check.sh lays it: under a name beside
    # its own and by a rename, synced ahead of it as this script's other renames are. A cache that
    # takes no file is no failure of init.
    [ -f "$kept" ] || { mkdir -p -- "${kept%/*}" && partial=$(mktemp "$kept.XXXXXX") &&
        cp -- "$made/archive" "$partial" && sync "$partial" &&
        mv -T -- "$partial" "$kept" && partial=; } 2>/dev/null ||
        echo "keep.sh: the cache ${kept%/*} took no copy of $name, so the next init fetches it anew" >&2 || :
    rm -f -- "$partial" || :
    tar --no-same-owner -xzf "$made/archive" -C "$made/bin" temporal-server temporal-sql-tool
    rm -f -- "$made/archive"
    cp -- "$tree/stack/temporal.yaml" "$tree/stack/dynamic.yaml" "$made/"
    od -An -N24 -tx1 /dev/urandom | tr -d ' \n' >"$made/password"
    {
        for offset in "${!PORTS[@]}"; do echo "${PORTS[offset]}=$((base + offset))"; done
        echo STACK_POSTGRES_USER=temporal
        echo STACK_DATABASE=temporal
        echo STACK_VISIBILITY_DATABASE=temporal_visibility
    } >"$made/settings"
    initdb -D "$made/cluster" -U temporal --auth=scram-sha-256 --encoding=UTF8 --no-locale \
        --pwfile="$made/password" >"$made/initdb.log" 2>&1 || {
        cat "$made/initdb.log" >&2
        fail "initdb failed"
    }
    printf "listen_addresses = '127.0.0.1'\nport = %s\nunix_socket_directories = ''\n" "$base" \
        >>"$made/cluster/postgresql.conf"
    # The two databases with their version tables, on a cluster that serves for this step alone.
    dir=$made STACK_POSTGRES_PORT=$base STACK_POSTGRES_USER=temporal
    export SQL_PASSWORD
    SQL_PASSWORD=$(<"$made/password")
    pg_ctl -D "$made/cluster" -l "$made/first.log" -w -t "$WAIT_SECONDS" start >/dev/null ||
        fail "the cluster did not start: $(tail -n 3 "$made/first.log")"
    trap 'pg_ctl -D "$made/cluster" -m immediate stop >/dev/null 2>&1 || true; rm -rf -- "$made"' EXIT
    for database in temporal temporal_visibility; do
        sql "$database" create-database >>"$made/first.log" 2>&1 &&
            sql "$database" setup-schema -v 0.0 >>"$made/first.log" 2>&1 ||
            fail "$database was not made: $(tail -n 3 "$made/first.log")"
    done
    pg_ctl -D "$made/cluster" -m fast -w stop >/dev/null
    sync -f "$made"
    mv -T -- "$made" "$given"
    trap - EXIT
    echo "keep.sh: $given holds temporal-server $version and an empty cluster on port $base"
    ;;
postgres:0)
    settings
    exec postgres -D "$dir/cluster"
    ;;
server:0)
    settings
    database_serves
    # `update-schema` ends at once on a schema at the pin.
    for pair in "$STACK_DATABASE temporal" "$STACK_VISIBILITY_DATABASE visibility"; do
        read -r database schema <<<"$pair"
        sql "$database" update-schema -s "postgresql/v12/$schema"
    done
    cd "$dir"
    exec "$dir/bin/temporal-server" --config-file "$dir/temporal.yaml" --allow-no-auth start
    ;;
namespace:1 | namespace:2)
    settings
    case ${2:-30} in
    *[!0-9]*) fail "DAYS is a number of days: $2" ;;
    0?* | ??????*) fail "DAYS has no leading zero and at most 5 digits: $2" ;;
    esac
    asked=$((${2:-30} * 86400))s url=http://127.0.0.1:$STACK_FRONTEND_HTTP_PORT/api/v1/namespaces
    server_serves
    # The answer's last line is its HTTP status, and the lines ahead of it are the server's words.
    said=$(curl --disable --silent --show-error --noproxy '*' --max-time 30 --write-out '\n%{http_code}' \
        --header 'Content-Type: application/json' \
        --data "{\"namespace\":\"$1\",\"workflowExecutionRetentionPeriod\":\"$asked\"}" "$url") ||
        fail "the namespace $1 was not registered"
    case ${said##*$'\n'}:${said%$'\n'*} in
    2[0-9][0-9]:*) echo "${said%$'\n'*}" >&2 ;;
    # A namespace that stands is told by the status 409 with the failure's type among its details.
    409:*'"@type":"type.googleapis.com/temporal.api.errordetails.v1.NamespaceAlreadyExistsFailure"'*)
        # It is no failure. It keeps what it holds, its retention among it.
        stands=$(curl --disable --silent --noproxy '*' --max-time 30 "$url/$1" |
            sed -n 's/.*"workflowExecutionRetentionTtl":"\([0-9]*s\)".*/\1/p') || stands=
        line="keep.sh: the namespace $1 stands already"
        [ "$stands" = "$asked" ] ||
            line+=", with the retention ${stands:-unread}; DAYS ${2:-30} ($asked) is not applied"
        echo "$line" >&2
        ;;
    *)
        echo "${said%$'\n'*}" >&2
        fail "the namespace $1 was not registered: the server answered ${said##*$'\n'}"
        ;;
    esac
    ;;
dump:1)
    settings
    # The staged name ends at the file's own, so a reader finds a whole dump or the one before it.
    # mktemp makes it beside the file: no one can tell its name ahead, and it opens no entry that stands.
    staged=$(mktemp -- "$1.staged.XXXXXX")
    trap 'rm -f -- "$staged"' EXIT
    # pg_dumpall's words are read and then printed, and gzip's go straight to the standard error.
    status=0
    said=$({ pg_dumpall -h 127.0.0.1 -p "$STACK_POSTGRES_PORT" -U "$STACK_POSTGRES_USER" \
        --no-role-passwords | gzip 2>&4 >"$staged"; } 4>&2 2>&1) || status=$?
    [ -z "$said" ] || echo "$said" >&2 || :
    if [ "$status" -ne 0 ]; then
        [[ $said != *'No space left on device'* ]] ||
            echo "keep.sh: the server's own directory $dir may be full: free space on its disk" >&2
        exit "$status"
    fi
    sync "$staged"
    mv -T -- "$staged" "$1"
    trap - EXIT
    ;;
load:1)
    settings
    gzip -t -- "$1" || fail "$1 is no whole dump"
    database_serves
    query() { psql -X -q -v ON_ERROR_STOP=1 -h 127.0.0.1 -p "$STACK_POSTGRES_PORT" -U "$STACK_POSTGRES_USER" "$@"; }
    # `init` makes the two databases with their version tables alone, and the first start of the server
    # makes the others. A database that holds one of those can hold updates, so it stays.
    held=$(query -d "$STACK_DATABASE" -tAc "SELECT to_regclass('namespaces')") ||
        fail "$given holds no database $STACK_DATABASE: make a new directory by init"
    [ -z "$held" ] || fail "a server has started on $given: make a new directory by init"
    # The dump makes both databases and its role anew; the role stands, with this directory's password.
    query -d postgres -c "DROP DATABASE $STACK_DATABASE" -c "DROP DATABASE $STACK_VISIBILITY_DATABASE"
    gzip -dc -- "$1" | sed "/^CREATE ROLE $STACK_POSTGRES_USER;\$/d" | query -d postgres >/dev/null ||
        fail "the load ended part of the way: make a new directory by init and load there"
    ;;
env:1)
    settings
    echo "TEMPORAL_ADDRESS=127.0.0.1:$STACK_FRONTEND_PORT"
    echo "TEMPORAL_NAMESPACE=$1"
    echo "SERVER_HTTP=http://127.0.0.1:$STACK_FRONTEND_HTTP_PORT/api/v1/namespaces/$1"
    ;;
*) usage ;;
esac
