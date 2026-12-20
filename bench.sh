#!/usr/bin/env bash
# ./bench.sh [--against REVISION] [ARGUMENT...]: runs the workload of docs/PERFORMANCE.md on the
# stack that ./check.sh starts, by `cargo bench --locked --bench workload` with the arguments,
# and prints its report. With --against it lays the commit REVISION resolves to under
# bench/<commit>/ of the cache directory of ./check.sh, once, builds that tree's own workload
# there, and the program runs the two arms by turns. A revision with no workload is refused.
set -euo pipefail

CACHE=${FACTORY_RUNTIME_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/factory-runtime}
case $CACHE in /*) ;; *) CACHE=$PWD/$CACHE ;; esac
# The example's directory, where given relative, is the caller's, read before the cd.
args=("$@")
for ((at = 1; at < ${#args[@]}; at++)); do
    if [ "${args[at - 1]}" = --example ]; then
        case ${args[at]} in /*) ;; *) args[at]=$PWD/${args[at]} ;; esac
    fi
done
set -- "${args[@]}"
cd "$(dirname "$0")"

fail() {
    echo "bench.sh: $*" >&2
    exit 1
}

base=()
if [ "${1:-}" = --against ]; then
    [ $# -ge 2 ] || fail "--against takes a revision"
    revision=$2
    shift 2
    commit=$(git rev-parse --verify --quiet "$revision^{commit}") ||
        fail "the revision $revision names no commit"
    git cat-file -e "$commit:benches/workload" 2>/dev/null ||
        fail "the revision $revision ($commit) holds no workload"
    tree=$CACHE/bench/$commit
    if [ ! -d "$tree" ]; then
        mkdir -p -- "$CACHE/bench"
        partial=$(mktemp -d "$tree.XXXXXX")
        trap 'rm -rf -- "$partial"' EXIT
        git archive "$commit" | tar -x -C "$partial"
        mv -T -- "$partial" "$tree"
        trap - EXIT
    fi
    # The base arm's harness, built in its own tree, where its build stays; a target directory
    # of the caller's would hold one binary for both arms.
    program=$(cd "$tree" && CARGO_TARGET_DIR=$tree/target cargo bench --locked --bench workload \
        --no-run --message-format=json |
        grep -F '"kind":["bench"]' | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -n 1)
    [ -n "$program" ] || fail "the workload of $commit did not build"
    base=(--base "$commit" --base-run "$program")
fi

exec ./check.sh cargo bench --locked --bench workload -- "${base[@]}" "$@"
