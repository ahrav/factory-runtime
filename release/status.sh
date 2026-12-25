#!/bin/sh
# A reader's check of a pinned release, as docs/RELEASING.md has it under "The status". In a clone
# of the release's repository it reads the tag and, at `main` as the clone fetched it, the status
# table, the table of records and the records, and prints what the project states of the release
# today: current, or one or more of missing, withdrawn, mismatched and failed. It reads no working
# tree and no clock, changes nothing and grants no use: an adopting factory's own check decides
# each use.
#
#   sh release/status.sh [--ref <ref>] [--platform '<kernel> <arch>'] <version> <commit> [<kind>]...
#
# <version> and <commit> are the reader's pin, and each <kind> is one of the five kinds whose
# records this repository writes, of those the reader's use rests on, as docs/ADOPTION.md names
# them. --platform is the reader's target, byte for byte as `uname -s` and `uname -m` print it,
# `Linux aarch64` or `Linux x86_64`; it is held to the record of each kind asked for. --ref names
# another ref than refs/remotes/origin/main, in full, or short as the remote-tracking branch of that
# name alone: origin/topic is refs/remotes/origin/topic.
# Status 0: current. Status 1: at least one line `fault:`. Status 2: no check ran to its end, no line
# `result:` stands, and one line on the standard error says why.
set -u
LC_ALL=C
export LC_ALL
# Set in the reader's environment, these have git match the check's paths by another rule.
unset GIT_LITERAL_PATHSPECS GIT_GLOB_PATHSPECS GIT_NOGLOB_PATHSPECS GIT_ICASE_PATHSPECS
# It has `git config` read another file than the clone's, and a partial clone would not show as one.
unset GIT_CONFIG
# Exported by the reader, or by a shell that exports each name it sets, one of these would hand a
# whole file or a cell of one to each program, and none would start.
set +a
unset text table records record found failures issues limits state skip file
unset stated_commit made_at made_on stated_failure
# A replacement object of the clone would stand for the object whose id the check reads.
export GIT_NO_REPLACE_OBJECTS=1
usage() {
    echo "usage: sh release/status.sh [--ref <ref>] [--platform '<kernel> <arch>'] <version> <commit> [<kind>]..." >&2
    exit 2
}
# A word of the call that no check can take is named in one line, also a word of several lines: the
# usage alone would send a reader back to the same word.
why() {
    printf 'status.sh: %s\n' "$1" | awk '{ printf "%s%s", sep, $0; sep = " " } END { print "" }' >&2
    exit 2
}
ref=refs/remotes/origin/main platform=''
while [ $# -gt 0 ]; do
    case $1 in
    --ref | --platform)
        # An empty value, as of a variable that is not set, would pass for an option not given.
        [ -n "${2:-}" ] || usage
        case $1 in --ref) ref=$2 ;; *) platform=$2 ;; esac
        shift 2
        ;;
    -*) usage ;;
    *) break ;;
    esac
done
[ $# -ge 2 ] || usage
version=$1 commit=$2
shift 2
case $version in
'' | *[!0-9.]*)
    why "the version is the release's number with no v ahead of it, as 0.1.0, and not $version"
    ;;
esac
is_id() { case $1 in *[!0-9a-f]*) false ;; *) [ ${#1} -eq 40 ] ;; esac; }
is_id "$commit" || why "the commit is its full id of 40 lower-case hex digits, and not $commit"
# Git opens the clone's grafts file at its first read of a commit, and at a FIFO there it waits.
grafts=$(git rev-parse --git-path info/grafts 2>/dev/null) && [ -e "$grafts" ] && [ ! -f "$grafts" ] &&
    why "$grafts is no regular file, and the check opens nothing there"
# In a partial clone git fetches what it reads and the clone lacks, the commit of a ref among it, so
# no ref is read ahead of this look; with no remote in reach, a file that stands at the view would
# read as missing. A remote's name can hold the word `true` as well, and only a value ends its line.
# Git fetches from a remote that has a filter also where its key `promisor` is false.
untold='git does not say whether this clone is partial'
promisor=$(git config --bool --get-regexp '^remote\..*\.promisor$' 2>/dev/null) || [ $? -eq 1 ] || why "$untold"
case $promisor in
*' true' | *' true
'*) promisor=yes ;;
*) promisor=$(git config --get-regexp '^remote\..*\.partialclonefilter$' 2>/dev/null) || [ $? -eq 1 ] || why "$untold" ;;
esac
[ -n "$promisor" ] || promisor=$(git config extensions.partialclone 2>/dev/null) || [ $? -eq 1 ] || why "$untold"
[ -z "$promisor" ] || why "this clone is partial, and the check reads a full one"
# The id that the ref of this full name holds; by the name git could read a ref that ends in it.
held() { git show-ref --verify --hash "$1" 2>/dev/null; }
# By git's rules a tag or a local branch of a short name would stand for the branch as fetched.
case $ref in refs/*) ;; *) ref=refs/remotes/$ref ;; esac
looked=$(held "$ref") && view=$(git rev-parse --verify --quiet "$looked^{commit}" 2>/dev/null) ||
    why "no commit stands at $ref in this directory's repository"
# A shallow clone's history ends at the commits that were fetched, and the commit at its end would
# read as the landing of each file that an earlier one changed. Git older than 2.15 prints the
# question back, which is no word that the clone is full.
case $(git rev-parse --is-shallow-repository 2>/dev/null || echo failed) in
false) ;;
true) why "this clone is shallow, and the check reads a full one: git fetch --unshallow" ;;
*) why "git does not say whether this clone is shallow, and git from 2.15 on does" ;;
esac
# A graft of the clone gives a commit other parents, and a landing would be read along them.
[ -n "$grafts" ] && [ ! -s "$grafts" ] ||
    why "$grafts holds a line, and the check reads no grafted history"

STATUS=release/status.tsv
# The bytes that a table or a record has at most, a working value: the check holds each whole.
BOUND=1048576
# These two ranges hold each byte but NUL. dash compares bytes as signed on x86-64, where \200 to \377
# come ahead of \001, so no one range holds both halves on every platform.
LOW=$(printf '\001') LOW_END=$(printf '\177') HIGH=$(printf '\200') HIGH_END=$(printf '\377')
NAMES='version	commit	subject	state	issues'
RECORD_NAMES='kind	version	commit	platform	record'
TAB='	'
NEWLINE='
'
# A row can establish evidence for its kind only if it names that kind's record.
KINDS='
local checks=checks.md
recovery=recovery.md
rollback=rollback.md
budgets=budgets.md
rollback rehearsal=rehearsal.md
'
# A word that is none of these kinds names no record that could stand at the view, and would read
# as a record that was taken out: the call names it, and no check runs. A word of two lines could
# meet the end of one kind's line and the start of the next.
for kind in "$@"; do
    case $kind in
    *"$NEWLINE"*) ;;
    *) case $KINDS in *"$NEWLINE$kind="*) continue ;; esac ;;
    esac
    [ "$kind" != 'target compatibility' ] ||
        kind="$kind, of which this repository writes no record yet"
    known=$(printf '%s' "$KINDS" | awk -F = 'NF > 1 { printf "%s, ", $1 }')
    why "the kinds of the check are ${known}and not $kind"
done
faults=''
fault() { # <word> <what was read>
    printf '%s\n' "fault: $1: $2"
    case " $faults " in *" $1 "*) ;; *) faults="$faults $1" ;; esac
}
# Reads into `instant` the committer's date, in UTC, and the committer of a commit; and of the
# landing of a file, the commit on the view's first-parent line that last changed it. The commit
# stands, and a file that stands at the view has a landing: a read that gives none has failed, as
# where the clone lacks an object, and the check ends there, which it could not do from inside a
# substitution. Git reads a commit with no time or no zone at status 0 and gives no date, and for a
# time past its range the first second of 1970: neither is a date that the history holds.
committed() { # <what is dated> <the commit, as git's arguments>...
    dated=$1
    shift
    instant=$(TZ=UTC git rev-list -1 --date=format-local:%Y-%m-%dT%H:%M:%SZ \
        --format='%cd by %cn' "$@" 2>/dev/null) || instant=''
    instant=${instant#*"$NEWLINE"}
    case $instant in
    '' | [!0-9]* | 1970-01-01T00:00:00Z*)
        why "the history that this clone holds does not read, and does not date $dated"
        ;;
    esac
}
landing() { committed "the landing of $1" --first-parent "$view" -- ":/$1"; }
# Reads into `text` a file that stands at the view, and ends above 0 where none does. Git stores a
# link's target as a blob, so only the entry's mode shows a regular file. A listing that fails is none
# that lacks the entry: the check ends there, as at an instant. The object is looked at and read by
# the entry's id. The check ends ahead of the read where it is no blob, since git would follow a tag
# to another object, and where it is above the bound; and behind it where the bytes do not hash to
# the id, which git gives with no word of it. The text that the check parses is itself what it hashes,
# with the last lines' ends that a substitution drops. A file with a NUL byte ends the check as well:
# a shell drops the byte, and a line can then open a block that the file does not open. A shell that
# keeps it could hand it to an awk that ends a line there, so each byte is looked at beside the count
# of them.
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
        case $text in *[!"$LOW"-"$LOW_END$HIGH"-"$HIGH_END"]*) ;; *) false ;; esac; then
        why "$1 holds a NUL byte, and the check reads text"
    fi
    [ "$(printf '%s' "$text" | git hash-object --stdin 2>/dev/null)" = "$id" ] || why "$other"
    text=$(printf '%s' "$text")
}
# Prints the one row of the table on the input whose cells <a> and <b> are <the two cells>, a tab
# between. It ends at 1 where no row is, at 2 where several are, and at 3 where the row has not
# five cells that each hold something, which a read by the shell would shift. A line's end may be
# CR and LF, as the release's test reads the table of records.
row() { # <a> <b> <the two cells>
    CELLS=$3 awk -F "$TAB" -v a="$1" -v b="$2" '
        { sub(/\r$/, "") }
        NR > 1 && $a "\t" $b == ENVIRON["CELLS"] {
            rows++
            line = $0
            whole = NF == 5
            for (i = 1; i <= NF; i++) if ($i == "") whole = 0
        }
        END {
            if (rows != 1) exit rows ? 2 : 1
            if (!whole) exit 3
            print line
        }'
}
# row() checks the shape of matching rows, so formed() validates all data rows before lookup. Each
# row that it prints states `current` of a release or `withdrawn`, and stated() rests on that.
formed() {
    KINDS=$KINDS awk -F "$TAB" '
        { sub(/\r$/, "") }
        NR > 1 {
            whole = NF == 5 && $1 !~ /[^0-9.]/ && $2 !~ /[^0-9a-f]/ && length($2) == 40
            if ($3 == "release") whole = whole && ($4 == "current" || $4 == "withdrawn")
            else whole = whole && $4 == "withdrawn" && index(ENVIRON["KINDS"], "\n" $3 "=")
            for (i = 1; i <= NF; i++) if ($i == "") whole = 0
            if (!whole) { bad = 1; next }
            # No two releases are cut at one commit.
            if ($3 == "release") { released[$1 FS $2]; if (cut[$2]++) bad = 1 } else of_kind[$1 FS $2]
        }
        { print }
        END {
            for (row in of_kind) if (!(row in released)) bad = 1
            exit bad
        }'
}
# What a record on the input states of its own run: a line for each row of the table under its
# heading `Commands`, as docs/RELEASING.md gives it under "The records", whose status is not 0. A
# line of a fenced block is no heading, and a row there is a row all the same: a table that is only
# quoted would otherwise hide a failure. Only a line of the fence's own character, as many or more
# with nothing behind them, closes the block, as in the test of the records. A table with no column
# `Status` states nothing here.
stated_failures() {
    awk -F '|' '
        { sub(/\r$/, ""); mark = $0; sub(/^[ \t]+/, "", mark) }
        match(mark, /^(`+|~+)/) && RLENGTH >= (fence ? fence : 3) {
            c = substr(mark, 1, 1)
            rest = substr(mark, RLENGTH + 1)
            if (!fence && (c == "~" || rest !~ /`/)) { opened = c; fence = RLENGTH }
            else if (fence && c == opened && rest !~ /[^ \t]/) fence = 0
        }
        /^## / && !fence { commands = $0 == "## Commands" }
        !commands || !/^\|/ { rows = 0; next }
        {
            command = $2
            status = $3
            gsub(/^[ \t]+|[ \t]+$/, "", command)
            gsub(/^[ \t]+|[ \t]+$/, "", status)
            how = status ~ /^[0-9]+$/ ? "at status" : "with a status that is no bare number:"
            if (++rows == 1) named = status == "Status"
            else if (named && status !~ /^0+$/ && !(rows == 2 && status ~ /^:?-+:?$/))
                print command, how, status
        }'
}

committed "the view, $view" "$view"
printf '%s\n' "view: $view, the commit at $ref, committed $instant"

# Is this the release I pinned. Where the view is the release's own tag, one look at it serves both.
tag=refs/tags/v$version
if { [ "$ref" = "$tag" ] || looked=$(held "$tag"); } &&
    tagged=$(git rev-parse --verify --quiet "$looked^{tag}^{commit}" 2>/dev/null); then
    if [ "$tagged" = "$commit" ]; then
        echo "release: the tag v$version names the pinned commit $commit"
    else
        fault mismatched "the tag v$version names $tagged, and the pin is $commit"
    fi
else
    fault missing "no annotated tag v$version stands in this clone"
fi

# Has the project withdrawn it, or a record. The release has to have its row; a kind has one only
# where its record is withdrawn.
stated() { # <subject> <the subject in words>
    found=$(printf '%s\n' "$table" | row 1 3 "$version$TAB$1")
    case $? in
    0) ;;
    1)
        [ "$1" != release ] || fault missing "$STATUS has no row of $2"
        return
        ;;
    2)
        fault mismatched "$STATUS has more than one row of $2"
        return
        ;;
    *)
        fault missing "the row of $2 breaks the form of $STATUS"
        return
        ;;
    esac
    IFS=$TAB read -r skip stated_commit skip state issues <<ROW
$found
ROW
    [ "$stated_commit" = "$commit" ] ||
        fault mismatched "$STATUS names $stated_commit for $2, and the pin is $commit"
    landing "$STATUS"
    case $1:$state in
    release:current)
        limits=''
        [ "$issues" = - ] || limits=" its limits stand in $issues;"
        printf '%s\n' "status: current;$limits the table last changed $instant"
        ;;
    *) fault withdrawn "$2, by $issues; by the date its commit states, no later than the table's last change, $instant" ;;
    esac
}
if ! read_file "$STATUS"; then
    fault missing "$STATUS does not stand at the view as a file"
    table=''
elif [ "${text%%"$NEWLINE"*}" != "$NAMES" ]; then
    fault missing "the first line of $STATUS is not its columns' names"
    table=''
else
    table=$(printf '%s\n' "$text" | formed) || fault missing "a row of $STATUS breaks the table's form"
    stated release "the release v$version"
fi

# For each kind the reader's use rests on: does its record stand at the view, made at the pinned
# commit and on the reader's platform, does it state each of its commands at status 0, and between
# which two commits was it run: no earlier than the commit it names and no later than its landing,
# by the dates that the two commits state.
file=release/evidence/v$version/records.tsv
read_file "$file" || text=''
records=$text
case ${records%%"$NEWLINE"*} in "$RECORD_NAMES" | "$RECORD_NAMES$(printf '\r')") ;; *) records='' ;; esac
[ $# -gt 0 ] || [ -z "$platform" ] ||
    printf '%s\n' "platform: $platform, compared with no record: no kind is asked for"
for kind in "$@"; do
    [ -z "$table" ] || stated "$kind" "the record of $kind of v$version"
    if ! found=$(printf '%s\n' "$records" | row 1 2 "$kind$TAB$version"); then
        fault missing "no record of $kind of v$version is named at the view by one row of five cells under the columns' names"
        continue
    fi
    IFS=$TAB read -r skip skip made_at made_on file <<ROW
$found
ROW
    case $KINDS in
    *"$NEWLINE$kind=$file$NEWLINE"*) ;;
    *)
        fault missing "the row of $kind of v$version names $file, which is not that kind's record"
        continue
        ;;
    esac
    file=release/evidence/v$version/$file
    if ! read_file "$file"; then
        fault missing "the record of $kind, $file, does not stand at the view as a file"
        continue
    fi
    record=$text
    # The cell reaches git as an argument, and one of another form can read there as an option.
    if ! is_id "$made_at"; then
        fault missing "the row of $kind of v$version names $made_at, which is no full commit id"
        continue
    fi
    # Git takes a tag's id for the commit that the tag names, and the cell then names no commit.
    if [ "$(git rev-parse --verify --quiet "$made_at^{commit}" 2>/dev/null)" != "$made_at" ]; then
        fault missing "the record of $kind names $made_at, which is no commit of this clone"
        continue
    fi
    committed "the commit that the record of $kind names, $made_at" "$made_at"
    ran=$instant
    landing "$file"
    landed=$instant
    window="by the dates its commits state, its run is no older than its commit, $ran, and no younger than its landing, $landed"
    ! awk 'BEGIN { exit !(ARGV[1] < ARGV[2]) }' "${landed%% *}" "${ran%% *}" ||
        window="the dates its commits state bound no run: its landing, $landed, is dated ahead of its commit, $ran"
    printf '%s\n' "$kind: $file, on $made_on; $window"
    [ "$made_at" = "$commit" ] ||
        fault mismatched "the record of $kind was made at $made_at, and the pin is $commit"
    [ -z "$platform" ] || [ "$made_on" = "$platform" ] ||
        fault mismatched "the record of $kind was made on $made_on, and the target is $platform"
    failures=$(printf '%s\n' "$record" | stated_failures) ||
        fault missing "the record of $kind, $file, does not read to its end"
    while IFS= read -r stated_failure; do
        [ -z "$stated_failure" ] || fault failed "the record of $kind states $stated_failure"
    done <<ROWS
$failures
ROWS
done

if [ -z "$faults" ]; then
    echo "result: current. The project has not withdrawn v$version at $commit, as this view shows it. It grants no use."
    exit 0
fi
echo "result:$faults. It grants no use."
exit 1
