#!/usr/bin/env bash
# Replays each of two commits' walks under the other (tests/replay_walk.rs).
#
#   tests/replay_walk/two_builds.sh <earlier commit> <later commit>
#
# It lays each commit's tree by `git archive` under the directory that WALK_SCRATCH names, or
# one of its own under TMPDIR, which it removes; copies the walk's file, the one that WALK_SOURCE
# names or this tree's tests/replay_walk.rs, into
# each as the program src/bin/replay_walk.rs, which builds with the package's own dependencies
# and none of its tests'; builds that program and keeps a copy of it; has each write its
# trace; and replays each trace under the other build. It ends at 0 where both replays are
# equal, at 1 where one differs, with that replay's report and, for a difference of a text
# alone, the two read-outs behind the same task compared; at 2 on any other failure.
#
# Both builds share one target directory, WALK_TARGET or one in the scratch directory, so the
# second builds the package alone. Each tree is laid with the time of its laying, since cargo
# keeps an artifact that no file of a tree is newer than, and the two trees are one package to
# it: with the commits' own times the second build would run the first one's code. For the same
# reason WALK_TARGET names no target directory of a work tree, whose own build a laid tree's
# artifacts would stand in for.
set -euo pipefail
# A command that fails outside a condition is a failure of the script's own, not a difference.
trap 'exit 2' ERR

[ $# -eq 2 ] || { echo "usage: $0 <earlier commit> <later commit>" >&2; exit 2; }
repo=$(cd "$(dirname "$0")/../.." && pwd)
walk=${WALK_SOURCE:-$repo/tests/replay_walk.rs}
[ -f "$walk" ] || { echo "no file of the walk: $walk" >&2; exit 2; }
made=
scratch=${WALK_SCRATCH:-}
if [ -z "$scratch" ]; then
    scratch=$(mktemp -d "${TMPDIR:-/tmp}/replay-walk.XXXXXX")
    made=$scratch
fi
trap '[ -z "$made" ] || rm -rf -- "$made"' EXIT
target=${WALK_TARGET:-$scratch/target}
mkdir -p -- "$scratch" "$target"
# The builds run in the laid trees, so a path that the caller gave from here is made whole.
scratch=$(cd -- "$scratch" && pwd)
target=$(cd -- "$target" && pwd)

names=(earlier later)
for at in 0 1; do
    build=${names[$at]}
    commit=$(git -C "$repo" rev-parse --verify -q "${@:$((at + 1)):1}^{commit}") ||
        { echo "no commit: ${@:$((at + 1)):1}" >&2; exit 2; }
    echo "== the $build build: $commit"
    rm -rf -- "${scratch:?}/$build"
    mkdir -p -- "$scratch/$build"
    git -C "$repo" archive "$commit" | tar -x -m -C "$scratch/$build"
    mkdir -p -- "$scratch/$build/src/bin"
    cp -- "$walk" "$scratch/$build/src/bin/replay_walk.rs"
    program=$(cd "$scratch/$build" && CARGO_TARGET_DIR="$target" cargo build --locked \
        --bin replay_walk --message-format=json 2>"$scratch/$build.build.log" |
        jq -r 'select(.reason == "compiler-artifact" and .target.name == "replay_walk")
            | .executable // empty' | tail -n 1) && [ -n "$program" ] ||
        { tail -n 20 "$scratch/$build.build.log" >&2; echo "the $build build failed" >&2; exit 2; }
    cp -- "$program" "$scratch/$build.walk"
    "$scratch/$build.walk" write "$scratch/$build.trace" ||
        { echo "the $build build wrote no trace" >&2; exit 2; }
done

status=0
for pair in "earlier later" "later earlier"; do
    read -r wrote replays <<<"$pair"
    echo "== the $wrote build's trace under the $replays build"
    trace=$scratch/$wrote.under-$replays.trace
    cp -- "$scratch/$wrote.trace" "$trace"
    rm -f -- "$trace.differences"
    ended=0
    "$scratch/$replays.walk" replay "$trace" || ended=$?
    [ "$ended" -le 1 ] && [ -e "$trace.differences" ] || exit 2
    [ "$ended" -eq 1 ] || continue
    status=1
    # A difference of a text: the writer's read-out behind the same task, beside the replay's.
    while IFS=$'\t' read -r kind line; do
        [ -e "$trace.$kind.read-out" ] || continue
        "$scratch/$wrote.walk" write "$trace.again" "$line" >/dev/null || exit 2
        echo "-- the read-outs behind line $line: the $wrote build's (-), the $replays build's (+)"
        diff -U 2 "$trace.again.read-out" "$trace.$kind.read-out" | tail -n +3 || true
    done <"$trace.differences"
done
exit $status
