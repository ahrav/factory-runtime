#!/usr/bin/env bash
# Replays each of two commits' walks under the other (tests/replay_walk.rs).
#
#   tests/replay_walk/two_builds.sh <earlier commit> <later commit>
#
# Each tree is played by its own walk, since the model of the driver stands in the walk's file and
# a change of the driver's step brings it along: one walk for both would read no build's driver.
# Where the earlier commit holds no walk, the later one's plays both, and a line says so.
# WALK_SOURCE, where it is given, names the caller's one walk for both trees.
#
# It lays each commit's tree by `git archive` in a directory of this run's own, which it makes
# under TMPDIR and removes, or under the directory that WALK_SCRATCH names and leaves there with
# its path printed; copies the tree's walk, read once, into
# each as the program src/bin/replay_walk.rs, which builds with the package's own dependencies
# and none of its tests'; builds that program and keeps a copy of it; has each write its
# trace; and replays each trace under the other build, held to the count and the digest that its
# writer printed. It ends at 0 where both replays are whole and
# equal, at 1 where one is not, with that replay's report and, for a difference of the record's
# read-out, the two read-outs behind the same task compared; at 2 on any other failure, with its
# cause on the last line of the error stream, a laid
# tree whose paths or bytes are not its commit's among them. No setting of the caller's converts
# the line ends of a laid file. Ahead of any build it refuses, at 2, a commit
# that tracks a symbolic link, since the copy of the walk's file could follow it out of the tree.
#
# The directories that TMPDIR, WALK_SCRATCH and WALK_TARGET name in a run of ./check.sh or of a
# test, and every directory through which their paths resolve, are trusted as docs/TRUST.md states
# it: the script owes no defense against another party that writes, links, mounts or swaps a name
# there between two of its steps.
#
# With WALK_HOLD at `default`, or at `hand` for an earlier commit named by hand, it holds the
# kinds found to the two trees' kept lines, tests/replay_walk/kept, by the later program's mode
# `hold`, whose status takes the place of the replays'. Where the earlier tree holds no walk and
# the later one's does not compile against it, it then ends at 3, with its cause on the last line
# as well.
#
# Both builds share one target directory, WALK_TARGET or one in the scratch directory, so the
# second builds the package alone. Each tree is laid with the time of its laying, since cargo
# keeps an artifact that no file of a tree is newer than, and the two trees are one package to
# it: with the commits' own times the second build would run the first one's code. For the same
# reason WALK_TARGET names no target directory of a work tree, whose own build a laid tree's
# artifacts would stand in for, so the stage of ./check.sh names the earlier build's own and not
# the head's; a caller's own build directory of cargo takes none of them, and
# a second run on one target directory waits for the first one's builds. A run by hand names no
# target directory of the command's cache: the command builds there under another lock.
set -euo pipefail
# A command that fails outside a condition is a failure of the script's own, not a difference.
trap 'echo "a command failed at line $LINENO of the script of two builds" >&2; exit 2' ERR
# The tree laid has the printed commit's paths: the git variables that check.sh clears, replacement
# refs off, as its stage has them, no option of tar from the caller, no attributes file of the
# system's or, at the archive, of the caller's, and no line ends that core.autocrlf or core.eol
# converts. The clone's own info/attributes stays in force: a path that it leaves out and a file
# that it rewrites (an export-subst, line ends) each end the script at 2. A `cd` of the script goes
# where its own argument says, the caller's CDPATH cleared.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_SHALLOW_FILE \
    GIT_GRAFT_FILE TAR_OPTIONS CDPATH
export GIT_NO_REPLACE_OBJECTS=1 GIT_ATTR_NOSYSTEM=1

[ $# -eq 2 ] || { echo "usage: $0 <earlier commit> <later commit>" >&2; exit 2; }
[[ ${WALK_HOLD:-hand} =~ ^(default|hand)$ ]] ||
    { echo "WALK_HOLD is neither default nor hand: $WALK_HOLD" >&2; exit 2; }
repo=$(cd "$(dirname "$0")/../.." && pwd)
git=$(git -C "$repo" rev-parse --absolute-git-dir)
[ -z "${WALK_SOURCE:-}" ] || [ -f "$WALK_SOURCE" ] ||
    { echo "no file of the walk: $WALK_SOURCE" >&2; exit 2; }
under=${WALK_SCRATCH:-${TMPDIR:-/tmp}}
mkdir -p -- "$under"
# The builds run in the repository's directory, for its cargo settings and its toolchain and none
# from above the scratch directory, so a path that the caller gave from here is made whole.
scratch=$(mktemp -d "$(cd -- "$under" && pwd -P)/replay-walk.XXXXXX")
if [ -n "${WALK_SCRATCH:-}" ]; then
    echo "== the trees and the traces: $scratch"
else
    trap 'rm -rf -- "$scratch"' EXIT
fi
target=${WALK_TARGET:-$scratch/target}
mkdir -p -- "$target"
target=$(cd -- "$target" && pwd)
exec {lock}>>"$target/replay-walk.lock"
flock "$lock"

names=(earlier later)
commits=() lent=
for at in 0 1; do
    build=${names[$at]}
    commit=$(git -C "$repo" rev-parse --verify -q "${@:$((at + 1)):1}^{commit}") ||
        { echo "no commit: ${@:$((at + 1)):1}" >&2; exit 2; }
    link=$(git -C "$repo" ls-tree -r "$commit" |
        awk '$1 == "120000" && !n++ { sub(/^[^\t]*\t/, ""); print }') ||
        { echo "git lists no tree of the $build commit $commit" >&2; exit 2; }
    [ -z "$link" ] ||
        { echo "the $build commit $commit tracks the symbolic link $link" >&2; exit 2; }
    commits+=("$commit")
done
# The two walks, each read once: the caller's one, else each commit's own.
if [ -n "${WALK_SOURCE:-}" ]; then
    cp -- "$WALK_SOURCE" "$scratch/later.rs"
    cp -- "$scratch/later.rs" "$scratch/earlier.rs"
else
    git -C "$repo" cat-file blob "${commits[1]}:tests/replay_walk.rs" >"$scratch/later.rs" 2>/dev/null ||
        { echo "the later commit ${commits[1]} holds no walk; WALK_SOURCE can name one" >&2; exit 2; }
    git -C "$repo" cat-file blob "${commits[0]}:tests/replay_walk.rs" >"$scratch/earlier.rs" \
        2>/dev/null || {
        echo "== the earlier commit ${commits[0]} holds no walk: the later commit's plays both"
        cp -- "$scratch/later.rs" "$scratch/earlier.rs"
        lent=1
    }
fi
for at in 0 1; do
    build=${names[$at]} commit=${commits[$at]}
    echo "== the $build build: $commit"
    mkdir -- "$scratch/$build"
    git -C "$repo" -c core.attributesFile=/dev/null -c core.autocrlf=false -c core.eol=lf \
        archive "$commit" |
        tar -x -m -C "$scratch/$build"
    # A path of both the commit and the laid tree stands twice in the sorted list. A path whose name
    # is line feeds alone passes this compare, and the test of the bytes behind it ends the script at
    # 2 where the laid tree lacks such a path of the commit. That test names each path as git quotes
    # it, which is how `hash-object --stdin-paths` reads a line that begins with a double quote.
    differs=$({ git -C "$repo" ls-tree -r -z --name-only "$commit" &&
        find "$scratch/$build" ! -type d -printf '%P\0'; } |
        LC_ALL=C sort -z | LC_ALL=C uniq -z -u | tr '\0' '\n')
    [ -z "$differs" ] ||
        { echo "the $build tree is not the commit's at the path ${differs%%$'\n'*}" >&2; exit 2; }
    laid=$(git -C "$repo" ls-tree -r --name-only "$commit" |
        git -C "$scratch/$build" --git-dir="$git" hash-object --no-filters --stdin-paths) &&
        [ "$laid" = "$(git -C "$repo" ls-tree -r "$commit" | awk '{ print $3 }')" ] ||
        { echo "the $build tree holds other bytes than the commit's" >&2; exit 2; }
    mkdir -p -- "$scratch/$build/src/bin"
    log=$scratch/$build.build.log
    cp -- "$scratch/$build.rs" "$scratch/$build/src/bin/replay_walk.rs"
    # Both of the package's units are built from this tree: a unit that cargo kept, as behind a clock
    # that stepped back, would be another tree's.
    program=$(cd "$repo" && CARGO_TARGET_DIR="$target" CARGO_BUILD_BUILD_DIR="$target" \
        CARGO_TERM_COLOR=never cargo build --locked \
        --config profile.dev.package.factory-runtime.opt-level=2 \
        --manifest-path "$scratch/$build/Cargo.toml" \
        --bin replay_walk --message-format=json-render-diagnostics 2>"$log" {lock}>&- |
        jq -r --arg manifest "$scratch/$build/Cargo.toml" 'select(
                .reason == "compiler-artifact" and .manifest_path == $manifest) |
            if .fresh then error("cargo kept an earlier build of \(.target.name)") else . end |
            select(.target.name == "replay_walk") | .executable // empty') &&
        [ -n "$program" ] || {
        # A code of the compiler's tells the walk's own mismatch from a failed link or write, for
        # which cargo's last words are the same.
        if [ "$build" = earlier ] && [ -n "$lent" ] && [ -n "${WALK_HOLD:-}" ] &&
            grep -q '(bin "replay_walk") due to' "$log" && grep -qE '^error\[E[0-9]+\]' "$log"; then
            echo "the later commit's walk does not compile against the earlier commit $commit," \
                "which holds none: $(grep -m 1 '^error' "$log")" >&2
            exit 3
        fi
        tail -n 20 "$log" >&2
        echo "the $build build failed" >&2
        exit 2
    }
    cp -- "$program" "$scratch/$build.walk"
    "$scratch/$build.walk" write "$scratch/$build.trace" >"$scratch/$build.stated" ||
        { echo "the $build build wrote no trace" >&2; exit 2; }
    cat -- "$scratch/$build.stated"
done
exec {lock}>&-

status=0
for pair in "earlier later" "later earlier"; do
    read -r wrote replays <<<"$pair"
    echo "== the $wrote build's trace under the $replays build"
    trace=$scratch/$wrote.under-$replays.trace
    cp -- "$scratch/$wrote.trace" "$trace"
    cp -- "$scratch/$wrote.stated" "$trace.stated"
    ended=0
    "$scratch/$replays.walk" replay "$trace" || ended=$?
    [ "$ended" -le 1 ] && [ -e "$trace.differences" ] ||
        { echo "the $replays build did not replay the $wrote build's trace" >&2; exit 2; }
    [ "$ended" -eq 1 ] || continue
    status=1
    # A difference of the read-out: the writer's behind the same task, beside the replay's.
    while IFS=$'\t' read -r kind line _; do
        [ -e "$trace.$kind.read-out" ] || continue
        "$scratch/$wrote.walk" write "$trace.again" "$line" >/dev/null ||
            { echo "the $wrote build wrote no read-out" >&2; exit 2; }
        echo "-- the read-outs behind line $line: the $wrote build's (-), the $replays build's (+)"
        # Status 1 of diff is the difference shown; any other is a failure.
        { diff -U 2 "$trace.again.read-out" "$trace.$kind.read-out" || [ $? -eq 1 ]; } |
            tail -n +3
    done <"$trace.differences"
done
[ -n "${WALK_HOLD:-}" ] || exit $status

echo "== the kept lines, the earlier commit named by $WALK_HOLD"
status=0
"$scratch/later.walk" hold "$WALK_HOLD" "$scratch"/{earlier,later}/tests/replay_walk/kept \
    "$scratch"/{earlier.under-later,later.under-earlier}.trace.differences || status=$?
[ "$status" -le 1 ] || { echo "the kept lines were not held" >&2; exit 2; }
exit $status
