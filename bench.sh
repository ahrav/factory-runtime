#!/usr/bin/env bash
# ./bench.sh [--against REVISION] [ARGUMENT...]: runs the workload of docs/PERFORMANCE.md on the
# stack that ./check.sh starts, by `cargo bench --locked --bench workload` with the arguments,
# and prints its report. With --against it lays the commit REVISION resolves to under
# bench/<commit>/ of the cache directory of ./check.sh, once, builds that tree's own workload
# there, and the program runs the two arms by turns. A revision with no workload is refused, one
# that tracks a symbolic link, and one that tracks a path at target, where that build stands.
# The trees of TREES_KEPT base arms stay there with their builds, the ones used last. A tree
# stands under its commit's name only whole and as its commit holds it: it is laid aside, marked
# and moved into place, and it goes by a move aside ahead of its removal; one with no mark, or one
# that differs from its commit, is laid again. One comparison at a time judges, removes and lays
# the cache's trees, and removes a tree only while it holds the lock $use exclusively.
set -euo pipefail
# A caller's options of tar would filter what is laid and what it is compared with alike.
unset TAR_OPTIONS
# A CDPATH of the caller's would lead the cd into the script's directory, by a relative word
# where the script is called by a relative path, into a directory of that name under one of
# its parts, whose check.sh would then run.
unset CDPATH
# Clearing inherited git paths lets git find the repository from the tree itself, as in
# ./check.sh: a GIT_DIR of the caller's would name the repository whose commit is laid and built.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_SHALLOW_FILE \
    GIT_GRAFT_FILE
# Replacement refs are off, as in ./check.sh, so git archives the commit that the report names.
export GIT_NO_REPLACE_OBJECTS=1

# A working value: how many trees of base arms stay in the cache, this run's among them.
TREES_KEPT=3

# The file of a tree that marks it laid whole, holding its commit.
MARK=.bench-laid

fail() {
    echo "bench.sh: $*" >&2
    exit 1
}

# remove_tree moves the entry $1 of bench/ in the cache aside, to a name that is no commit's, and
# removes it there without crossing a file system, so a removal cut short leaves no part of a tree
# under a commit's name. An entry that is gone already is no fault.
remove_tree() {
    local aside=$CACHE/bench/.gone.$1.$$.$RANDOM
    mv -T -- "$CACHE/bench/$1" "$aside" 2>/dev/null || [ ! -e "$CACHE/bench/$1" ] || return 1
    rm -rf --one-file-system -- "$aside"
}

# keep_trees marks the tree of the commit $1 as used now, and removes each other commit's tree
# under bench/ of the cache but the TREES_KEPT - 1 used last, with its build and without crossing
# a file system, and what a removal cut short left aside. A directory there whose name is no
# commit's stays; a tree that does not go is named, and the run goes on. The listing is read by
# whole names, and where it fails no tree is pruned; nor is one while another comparison, which
# holds the lock $use shared, runs.
keep_trees() {
    local entry name kept=1 list entries=()
    touch -- "$CACHE/bench/$1"
    flock -n "$use" || {
        echo "bench.sh: the trees were not pruned: another comparison runs" >&2
        return 0
    }
    list=$(mktemp) && find "$CACHE/bench" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %f\0' |
        sort -zrn >"$list" && mapfile -t -d '' entries <"$list" || {
        rm -f -- "$list"
        echo "bench.sh: the trees in $CACHE/bench were not pruned" >&2
        return 0
    }
    rm -f -- "$list"
    for entry in "${entries[@]}"; do
        name=${entry#* }
        if [[ $name =~ ^\.gone\.[0-9a-f]{40}([0-9a-f]{24})?\.[0-9]+\.[0-9]+$ ]]; then
            rm -rf --one-file-system -- "$CACHE/bench/$name" 2>/dev/null || true
            continue
        fi
        [[ $name =~ ^[0-9a-f]{40}([0-9a-f]{24})?$ && $name != "$1" ]] || continue
        if [ "$kept" -lt "$TREES_KEPT" ]; then
            kept=$((kept + 1))
        else
            remove_tree "$name" ||
                echo "bench.sh: the tree of $name in $CACHE/bench was not removed" >&2
        fi
    done
}

# as_committed says whether the tree of the commit $1 under bench/ of the cache stands as the
# commit's archive $2 holds it: its mark is a plain file that names the commit, the archive's files
# have their content there, and the tree has the archive's names and no other, the mark and the
# build directory apart. A mode, an owner and a time that differ are passed over: git archives
# modes and an owner of its own. It runs in the C locale, since it reads tar's words. The
# archive's names drop their leading ./, and its top's own entry goes; the tree's names are cut
# line by line as the archive's are, so a name with a line feed behind a slash reads alike in
# both, and one whose lines read otherwise in the two refuses the tree. A program of
# it that fails
# or is ended leaves the tree unproved, which reads as a tree that differs, and so does a text that
# the shell cannot hand to one, which ends at 1; tar alone ends at 1 where all is well.
as_committed() (
    export LC_ALL=C
    cd -- "$CACHE/bench/$1" 2>/dev/null && [ -f "$MARK" ] && [ ! -L "$MARK" ] &&
        [ "$(cat -- "$MARK")" = "$1" ] || exit 1
    told=$(tar --compare -f "$2" 2>&1) || [ $? -eq 1 ] || exit 1
    differs=$(sed -E '/: (Mode|Uid|Gid|Mod time) differs$/d' <<<"$told") || exit 1
    [ -z "$differs" ] || exit 1
    due=$(tar --quoting-style=literal -tf "$2" | sed '1{/^\.\/$/d}; s|^\./||; s|/$||' | sort) ||
        exit 1
    held=$(find . -mindepth 1 \( -path ./target -o -path "./$MARK" \) -prune -o -printf '%P\n' |
        sed 's|^\./||; s|/$||' | sort) || exit 1
    [ "$due" = "$held" ]
)

# odd_paths prints each path that the commit $1 holds and the tree $2 lacks, or the other way,
# the mark and the build directory apart, with ? for a line feed in it: a path of both stands
# twice in the sorted list, by its whole name. The attributes files of the
# commit, which git still reads, can leave a path out of an archive. What they rewrite in a
# file is not compared.
odd_paths() {
    { git ls-tree -r -z --name-only "$1" && cd -- "$2" && find . -mindepth 1 \
        \( -path ./target -o -path "./$MARK" \) -prune -o ! -type d -printf '%P\0'; } |
        LC_ALL=C sort -z | LC_ALL=C uniq -z -u | tr '\n\0' '?\n'
}

# no_odd_paths ends the command where odd_paths of the commit $1 and the tree $2 fails, or prints
# a path: at the first it prints.
no_odd_paths() {
    local differs
    differs=$(odd_paths "$1" "$2") || fail "the paths of $1 and of its tree were not compared"
    [ -z "$differs" ] || fail "the tree of $1 is not the commit's at the path ${differs%%$'\n'*}"
}

# The caller's relative paths are read against the caller's directory, before the cd, and
# ./check.sh gets them absolute.
CACHE=${FACTORY_RUNTIME_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/factory-runtime}
case $CACHE in /*) ;; *) CACHE=$PWD/$CACHE ;; esac
export FACTORY_RUNTIME_CACHE=$CACHE
case ${TMPDIR:-} in /* | '') ;; *) export TMPDIR=$PWD/$TMPDIR ;; esac
case ${RUSTC:-} in /* | '') ;; */*) export RUSTC=$PWD/$RUSTC ;; esac
args=("$@")
for ((at = 0; at < ${#args[@]}; at++)); do
    if [ "$at" -gt 0 ] && [ "${args[at - 1]}" = --example ]; then
        case ${args[at]} in /*) ;; *) args[at]=$PWD/${args[at]} ;; esac
    elif [ "${args[at]}" = --against ] && [ "$at" -gt 0 ]; then
        fail "--against goes first"
    fi
done
set -- ${args[@]+"${args[@]}"}
cd "$(dirname "$0")"

base=()
if [ "${1:-}" = --against ]; then
    [ $# -ge 2 ] || fail "--against takes a revision"
    # The base arm's program is read from Cargo's JSON, which writes these characters escaped.
    case $CACHE in
    *[\"\\[:cntrl:]]*)
        fail "the cache directory's path holds a quote, a backslash or a control character: $CACHE"
        ;;
    esac
    command -v flock >/dev/null ||
        fail "the program flock is not on the PATH; the README lists the prerequisites"
    revision=$2
    shift 2
    commit=$(git rev-parse --verify --quiet "$revision^{commit}") ||
        fail "the revision $revision names no commit"
    git cat-file -e "$commit:benches/workload" 2>/dev/null ||
        fail "the revision $revision ($commit) holds no workload"
    # git archive obeys the clone's own attributes file, which can leave a path out of the tree
    # and rewrite a file in it under the commit's id. So a file there that holds a byte, or that
    # is no plain file, which an open can wait on, or a symbolic link, behind which a file can come
    # to stand, ends the command ahead of the archive, as in ./check.sh. git names the file, a
    # linked work tree's too.
    attributes=$(git rev-parse --git-path info/attributes) ||
        fail "git names no attributes file of the clone"
    [ ! -L "$attributes" ] &&
        { [ ! -e "$attributes" ] || { [ -f "$attributes" ] && [ ! -s "$attributes" ]; }; } ||
        fail "the clone's attributes file $attributes holds lines that git archive obeys, or is" \
            "no plain file; no tree is laid under it"
    tree=$CACHE/bench/$commit
    archive=$(mktemp) partial=
    trap 'rm -rf -- "$archive" ${partial:+"$partial"}' EXIT
    # No attributes file of the system's or of the caller's configuration filters the archive,
    # the clone's own holds no byte, and no setting of the caller's converts a line's end in it.
    GIT_ATTR_NOSYSTEM=1 git -c core.attributesFile=/dev/null -c core.autocrlf=false \
        -c core.eol=lf archive "$commit" >"$archive"
    # The build can read through a link, out of the commit. tar's verbose listing starts a link's
    # line with an l, and sets an arrow and the link's target behind its path, which may hold an
    # arrow itself; the plain listing holds the same entries in the same order, a path a line.
    links=$(LC_ALL=C tar -tvf "$archive" | sed -n '/^l/=')
    [ -z "$links" ] || {
        link=$(LC_ALL=C tar -tf "$archive" | sed -n "${links%%$'\n'*}{s|^\./||;p}")
        fail "the revision $revision ($commit) tracks the symbolic link $link"
    }
    # Each comparison holds $lay exclusively from the judging of the trees through their pruning, and
    # a shared lock on $use through its runs. Removing a tree requires an exclusive lock on $use.
    # Linux's NFSv4 client refuses a shared flock on a file that is open for writing alone.
    mkdir -p -- "$CACHE/bench"
    exec {lay}>>"$CACHE/bench.lay.lock" {use}<>"$CACHE/bench.use.lock"
    flock "$lay" || fail "the lock $CACHE/bench.lay.lock was not taken"
    # A tree that does not stand as its commit holds it, or whose paths are not its commit's,
    # goes with its build, and is laid again.
    # Another comparison's shared lock prevents the removal, because its runs may use $tree.
    if ! as_committed "$commit" "$archive" || ! differs=$(odd_paths "$commit" "$tree") ||
        [ -n "$differs" ]; then
        [ ! -e "$tree" ] || flock -n "$use" ||
            fail "the tree of $commit does not stand as its commit holds it, and another comparison runs"
        remove_tree "$commit" || [ ! -e "$tree" ] ||
            fail "the tree of $commit does not stand as its commit holds it and was not removed"
        # A HUP or a TERM waits for the program that lays the tree, so the removal of the part on exit
        # meets no file that comes behind it.
        trap 'exit 129' HUP
        trap 'exit 143' TERM
        partial=$(mktemp -d "$tree.XXXXXX")
        tar -x -f "$archive" -C "$partial"
        # A path of the revision's own where the mark goes would be overwritten.
        [ ! -e "$partial/$MARK" ] ||
            fail "the revision $revision ($commit) holds the path $MARK"
        # A path of the revision's own where the base arm's build goes is left out of the tree's
        # names in the comparison, as the build is.
        [ ! -e "$partial/target" ] ||
            fail "the revision $revision ($commit) holds the path target, where its build stands"
        # No tree comes to stand under its commit's name that lacks a path of the commit.
        no_odd_paths "$commit" "$partial"
        printf '%s\n' "$commit" >"$partial/$MARK"
        # An earlier revision's run, which takes no lock, may have laid the tree first; its tree
        # stands, where it is one: as the archive holds it and, since an archive can lack a path of
        # its commit and the look above read the part alone, with the commit's paths.
        mv -T -- "$partial" "$tree" 2>/dev/null || [ -d "$tree" ] ||
            fail "the tree of $commit was not laid"
        as_committed "$commit" "$archive" ||
            fail "the tree of $commit does not stand as its commit holds it"
        no_odd_paths "$commit" "$tree"
    fi
    rm -rf -- "$archive" ${partial:+"$partial"}
    trap - EXIT HUP TERM
    keep_trees "$commit"
    # Shared from here to the end of the runs; it waits for none, since $lay is held.
    flock -s "$use"
    exec {lay}>&-
    # The base arm's harness, built in its own tree, where its build stays while the tree does; a
    # target or a build directory of the caller's would hold one build for both arms, and keep the
    # build of a tree that went. The diagnostics go to the error stream.
    program=$(cd "$tree" && CARGO_TARGET_DIR=$tree/target CARGO_BUILD_BUILD_DIR=$tree/target \
        cargo bench --locked --bench workload \
        --no-run --message-format=json-render-diagnostics |
        grep -F '"kind":["bench"]' | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -n 1) ||
        fail "the workload of $commit did not build"
    [ -n "$program" ] || fail "the workload of $commit did not build"
    base=(--base "$commit" --base-run "$program")
fi

# A run of the workload reads no earlier build, so a commit that the caller names for one is dropped.
unset FACTORY_RUNTIME_REPLAY_BASE
exec ./check.sh cargo bench --locked --bench workload -- ${base[@]+"${base[@]}"} "$@"
