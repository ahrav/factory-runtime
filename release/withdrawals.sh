#!/bin/sh
# The maintainers' check of a change to the status table, which docs/RELEASING.md gives with its
# fetch under "The status": a withdrawn row stays. It prints each row that
# refs/remotes/origin/main reads `withdrawn` and that the table at HEAD does not hold byte for
# byte. It reads no working tree and no replacement object, and changes nothing.
# Status 0: the head holds each such row. Status 1: at least one row is printed. Status 2: no
# check ran, and the standard error says why.
set -u
LC_ALL=C
export LC_ALL
export GIT_NO_REPLACE_OBJECTS=1
# In a partial clone git would fetch a promised table and write it into the store.
export GIT_NO_LAZY_FETCH=1
# The check reads no history, and git waits at a FIFO in the place of the clone's grafts.
export GIT_GRAFT_FILE=/dev/null
# The caller's own of these would change how git matches the path, or hand each program a table, as
# a shell does that exports each name it sets.
set +a
unset GIT_LITERAL_PATHSPECS GIT_GLOB_PATHSPECS GIT_NOGLOB_PATHSPECS GIT_ICASE_PATHSPECS text main
BOUND=1048576
LOWEST=$(printf '\001') ASCII=$(printf '\177') ABOVE=$(printf '\200') HIGHEST=$(printf '\377')
TAB='	'
why() { printf 'withdrawals.sh: at %s: %s\n' "$side" "$1" >&2; exit 2; }
# The twin of read_file in release/status.sh, whose comment says what each line holds: a case of
# tests/status_check.rs holds the two, and the six values above, to one text.
read_file() { # <path>
    text=''
    entry=$(git ls-tree --full-tree "$view" -- "$1" 2>/dev/null) ||
        why "the history that this clone holds does not read, and does not list $1"
    case $entry in 100*) ;; *) return 1 ;; esac
    entry=${entry%%"$TAB"*}
    id=${entry##* }
    other="this clone's store gives other bytes for $1 than the tree names"
    size=$(printf '%s\n' "$id" |
        git cat-file --batch-check='%(objecttype) %(objectsize)' 2>/dev/null)
    case $size in 'blob '*) size=${size#* } ;; '' | *' missing') return 1 ;; *) why "$other" ;; esac
    [ "$size" -le $BOUND ] ||
        why "$1 is of $size bytes, and the check reads a file of at most $BOUND"
    # A shell may say on the standard error that it dropped a byte. The dot keeps the last lines' ends.
    { text=$(git cat-file blob "$id" && echo .); } 2>/dev/null || return 1
    text=${text%.}
    if [ ${#text} -ne "$size" ] ||
        case $text in *[!"$LOWEST"-"$ASCII""$ABOVE"-"$HIGHEST"]*) ;; *) false ;; esac; then
        why "$1 holds a NUL byte, and the check reads text"
    fi
    [ "$(printf '%s' "$text" | git hash-object --stdin 2>/dev/null)" = "$id" ] || why "$other"
    text=$(printf '%s' "$text")
}
# Reads into `text` the table at the commit that the ref of this full name holds, looked up once.
# By the name alone git could take another ref that ends in it.
table() { # <side> <ref>
    side=$1
    looked=$(git show-ref --verify --hash "$2" 2>/dev/null) &&
        view=$(git rev-parse --verify --quiet "$looked^{commit}" 2>/dev/null) ||
        why "no commit stands at $2 in this directory's repository"
    read_file release/status.tsv || why "release/status.tsv does not read as a file"
}
table origin/main refs/remotes/origin/main
main=$text
table HEAD HEAD
# A row is printed only where each byte of the two tables, with a line's end behind each, came here.
side='the comparison'
printf '%s\n' "$text" "$main" | awk -F '\t' -v head=$((${#text} + 1)) -v both=$((${#text} + ${#main} + 2)) '
    { came += length($0) + 1 }
    came <= head { held[$0]; next }
    $4 == "withdrawn" && !($0 in held) { lost = lost $0 "\n" }
    END { if (came != both) exit 2; printf "%s", lost; exit lost != "" }'
ended=$?
[ $ended -le 1 ] || why "awk did not take the two tables whole"
exit $ended
