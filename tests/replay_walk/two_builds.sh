#!/usr/bin/env bash
# Replays each of two commits' walks under the other (tests/replay_walk.rs).
#
#   tests/replay_walk/two_builds.sh <earlier commit> <later commit>
#
# It lays each commit's tree by `git archive` in a directory of this run's own, which it makes
# under TMPDIR and removes, or under the directory that WALK_SCRATCH names and leaves there with
# its path printed; copies the walk's file, the one that WALK_SOURCE
# names or this tree's tests/replay_walk.rs, read once, into
# each as the program src/bin/replay_walk.rs, which builds with the package's own dependencies
# and none of its tests'; builds that program and keeps a copy of it; has each write its
# trace; and replays each trace under the other build. It ends at 0 where both replays are
# equal, at 1 where one differs, with that replay's report and, for a difference of the record's
# read-out, the two read-outs behind the same task compared; at 2 on any other failure.
#
# Both builds share one target directory, WALK_TARGET or one in the scratch directory, so the
# second builds the package alone. Each tree is laid with the time of its laying, since cargo
# keeps an artifact that no file of a tree is newer than, and the two trees are one package to
# it: with the commits' own times the second build would run the first one's code. For the same
# reason WALK_TARGET names no target directory of a work tree, whose own build a laid tree's
# artifacts would stand in for, a caller's own build directory of cargo takes none of them, and
# a second run on one target directory waits for the first one's builds.
set -euo pipefail
# A command that fails outside a condition is a failure of the script's own, not a difference.
trap 'exit 2' ERR
# The tree laid is the printed commit's: the git variables that check.sh clears, replacement refs
# off, as its stage has them, and no option of tar from the caller.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_SHALLOW_FILE \
    GIT_GRAFT_FILE TAR_OPTIONS
export GIT_NO_REPLACE_OBJECTS=1

[ $# -eq 2 ] || { echo "usage: $0 <earlier commit> <later commit>" >&2; exit 2; }
repo=$(cd "$(dirname "$0")/../.." && pwd)
walk=${WALK_SOURCE:-$repo/tests/replay_walk.rs}
[ -f "$walk" ] || { echo "no file of the walk: $walk" >&2; exit 2; }
under=${WALK_SCRATCH:-${TMPDIR:-/tmp}}
mkdir -p -- "$under"
# The builds run in the laid trees, so a path that the caller gave from here is made whole.
scratch=$(mktemp -d "$(cd -- "$under" && pwd)/replay-walk.XXXXXX")
if [ -n "${WALK_SCRATCH:-}" ]; then
    echo "== the trees and the traces: $scratch"
else
    trap 'rm -rf -- "$scratch"' EXIT
fi
target=${WALK_TARGET:-$scratch/target}
mkdir -p -- "$target"
target=$(cd -- "$target" && pwd)
cp -- "$walk" "$scratch/replay_walk.rs"
exec {lock}>>"$target/replay-walk.lock"
flock "$lock"

names=(earlier later)
for at in 0 1; do
    build=${names[$at]}
    commit=$(git -C "$repo" rev-parse --verify -q "${@:$((at + 1)):1}^{commit}") ||
        { echo "no commit: ${@:$((at + 1)):1}" >&2; exit 2; }
    echo "== the $build build: $commit"
    mkdir -- "$scratch/$build"
    git -C "$repo" archive "$commit" | tar -x -m -C "$scratch/$build"
    mkdir -p -- "$scratch/$build/src/bin"
    cp -- "$scratch/replay_walk.rs" "$scratch/$build/src/bin/replay_walk.rs"
    program=$(cd "$scratch/$build" && CARGO_TARGET_DIR="$target" CARGO_BUILD_BUILD_DIR="$target" \
        cargo build --locked \
        --bin replay_walk --message-format=json 2>"$scratch/$build.build.log" {lock}>&- |
        jq -r 'select(.reason == "compiler-artifact" and .target.name == "replay_walk")
            | .executable // empty' | tail -n 1) && [ -n "$program" ] ||
        { tail -n 20 "$scratch/$build.build.log" >&2; echo "the $build build failed" >&2; exit 2; }
    cp -- "$program" "$scratch/$build.walk"
    "$scratch/$build.walk" write "$scratch/$build.trace" ||
        { echo "the $build build wrote no trace" >&2; exit 2; }
done
exec {lock}>&-

status=0
for pair in "earlier later" "later earlier"; do
    read -r wrote replays <<<"$pair"
    echo "== the $wrote build's trace under the $replays build"
    trace=$scratch/$wrote.under-$replays.trace
    cp -- "$scratch/$wrote.trace" "$trace"
    ended=0
    "$scratch/$replays.walk" replay "$trace" || ended=$?
    [ "$ended" -le 1 ] && [ -e "$trace.differences" ] || exit 2
    [ "$ended" -eq 1 ] || continue
    status=1
    # A difference of the read-out: the writer's behind the same task, beside the replay's.
    while IFS=$'\t' read -r kind line; do
        [ -e "$trace.$kind.read-out" ] || continue
        "$scratch/$wrote.walk" write "$trace.again" "$line" >/dev/null || exit 2
        echo "-- the read-outs behind line $line: the $wrote build's (-), the $replays build's (+)"
        diff -U 2 "$trace.again.read-out" "$trace.$kind.read-out" | tail -n +3 || true
    done <"$trace.differences"
done
exit $status
