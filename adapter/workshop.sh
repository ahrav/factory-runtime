#!/bin/sh
# The workshop adapter: it connects a factory that keeps its duties and their holders as plain
# files to the runtime's commands at one pinned release. It answers for nobody: a delivered
# instruction completes nothing.
#
#   sh adapter/workshop.sh version
#   sh adapter/workshop.sh start <profile> <responsibility> <id>
#   sh adapter/workshop.sh deliver <profile> <id>
#   sh adapter/workshop.sh bring <profile> <id>
#
# `start` writes one request from the duty's one line of the factory's table, at
# <work>/<id>/request.json, and runs the runtime's `request` on it in the foreground until the
# update ends. `deliver` carries the instruction that the runtime laid for the request's owner or
# successor to the holder's place, <places>/<holder>/<id>.<n>.md, once for each authority version
# <n>. `bring` takes the holder's own file <id>.<n>.answer there, where its bytes are the answer
# line of the delivered instruction, and runs the runtime's `answer`. Each command acts once.
#
# Status 0: done, or nothing left to do. 1: a command of the runtime ended above 0, or at the
# bound of `answer`. 2: usage. 3: the adapter refused, or passed over an entry at a delivery's
# name. 4: `bring` passed over an entry of a holder's place, also where it brought another answer.
#
# The profile, the table, the holders' file and the work directory are the factory's own and
# trusted. A holder's place is another party's: the adapter works there by bare names from the
# place as its working directory, opens nothing through a link, replaces nothing that stands and
# takes a plain file's bytes alone. Its tests of a name's kind and its change into a place look up
# what a link names and read no byte through it, so a link to a file system that does not answer
# holds that run. The shell cannot read the kind of a file it has opened, so an entry swapped
# behind its test is read as bytes, through no link and with no wait.
set -u
LC_ALL=C
export LC_ALL
unset CDPATH

# The pin: the release's tag, which never moves, and its contract's version; and the adapter's own.
RELEASE=v0.2.1
CONTRACT=0
VERSION=0.2.1
# Working values: how long one call of `answer` may take, since the pinned release's commands set
# no bound of their own, and the longest answer file that is read as one.
ANSWER_SECONDS=30
KILL_SECONDS=5
ANSWER_BYTES=256
NEWLINE='
'

usage() {
    echo 'usage: sh adapter/workshop.sh version | start <profile> <responsibility> <id> | deliver <profile> <id> | bring <profile> <id>' >&2
    exit 2
}
say() { printf 'workshop.sh: %s\n' "$*"; }
refuse() {
    say "$*" >&2
    exit 3
}
# An id and a holder's name each name a directory.
is_name() { case $1 in '' | *[!A-Za-z0-9_-]*) false ;; *) [ ${#1} -le 200 ] ;; esac; }
stands() { [ -e "$1" ] || [ -L "$1" ]; }
is_plain() { [ -f "$1" ] && [ ! -L "$1" ]; }
# Whether the resolved path <a> is <b> or lies inside it. The root's own slash goes ahead of the
# pattern: bash matches nothing by one that takes it off to an empty text.
inside() { set -- "$1/" "${2%/}"; case $1 in "$2"/*) ;; *) false ;; esac; }
# Puts what a command prints into `out`, with the line feeds kept that end a path it prints, where
# the shell's own substitution drops them.
kept() { out=$("$@" && printf .) && out=${out%?.}; }

# Refuses a path of the profile, called <what>, that resolves inside the places.
# Each directory of the path as given is held to it too, up to the profile's own, which is real.
outside() { # <what> <path>
    case $2 in /*) ;; *) kept pwd -P && set -- "$1" "$out/$2" || refuse "$1, $2, does not resolve" ;; esac
    kept readlink -m -- "$2" || refuse "$1, $2, does not resolve"
    ! inside "$out" "$places" || refuse "$1, $out, lies inside the field \`places\`, $places"
    case ${2%/*} in '' | "$own") ;; *) outside "$1" "${2%/*}" ;; esac
}

# Reads the profile into the variables that the assignments below name, each path absolute against
# the profile's directory, and refuses first a release that is text other than the pin's and a
# binary that is not the stated one; then a profile of another form, by the field's name, and places
# that would let a holder write where the runtime works. A text with a control character is none.
read_profile() { # <profile>
    # A part of the PATH that is empty or relative finds a tool in the working directory, which is a
    # holder's place later on.
    case :${PATH-}: in *:[!/]*) refuse 'the PATH has an empty part or one that is no absolute path' ;; esac
    case $1 in */*) own=${1%/*}/ ;; *) own=. ;; esac
    [ -f "$1" ] && out=$(cd -P -- "$own" && pwd -P && printf .) || refuse "no profile stands at $1"
    own=${out%?.}
    case $own/$1 in *"$NEWLINE"*) refuse "the profile's own path holds a line feed" ;; esac
    profile=$own/${1##*/}
    values=$(jq -rs --arg own "$own" --arg pin "$RELEASE" '
        def is($kind):
            if $kind == "text" or $kind == "path"
            then type == "string" and length > 0
                and (explode | all(. > 31 and (. < 127 or . > 159)))
            else type == $kind end;
        def faults($at; $kinds):
            . as $object
            | (keys_unsorted - ($kinds | keys) | .[] | "the unknown field \($at + . | tojson)"),
              ($kinds | keys_unsorted[] | . as $name
                | if ($object | has($name) | not) then "no field `\($at)\($name)`"
                  elif ($object[$name] | is($kinds[$name]) | not)
                  then "the field `\($at)\($name)` as no \($kinds[$name])"
                  else empty end);
        def absolute: if startswith("/") then . else $own + "/" + . end;
        {duty_deadline_seconds: "number", deadline_seconds: "number"} as $pair
        | .[0] as $profile
        | if length != 1 or ($profile | type) != "object" then {fault: "no one JSON object"}
          else $profile | first(
            (.runtime | objects | .release | select(is("text") and . != $pin) | {other: .}),
            (({runtime} | faults(""; {runtime: "object"})), (.runtime
                | faults("runtime."; {binary: "path", release: "text", sha256: "text"})) | {fault: .}),
            (first((select(.profile != 0) | "the field `profile` as another value than 0"),
            faults(""; $pair + {profile: "number", runtime: "object", table: "object",
                holders: "object", scope: "text", target: "path", places: "path", work: "path"}
                + if has("deadlines") then {deadlines: "object"} else {} end),
            (.table | faults("table."; {file: "path", responsibility: "text", role: "text",
                successor: "text", change: "text"})),
            (.holders | faults("holders."; {file: "path", role: "text", holder: "text"})),
            (.deadlines // {} | . as $all | (keys_unsorted[] | select(is("text") | not)
                    | "a name in the field `deadlines` as no text"),
                faults("deadlines."; map_values("object")),
                (keys_unsorted[] | . as $name | $all[$name] | faults("deadlines.\($name)."; $pair))),
            "") | {later: .}))
          end
        | @sh "other=\(.other // "") fault=\(.fault // "") later=\(.later // "")",
          (select(has("later")) | $profile
            | @sh "binary=\(.runtime.binary | absolute) sum=\(.runtime.sha256)"),
          (select(.later == "") | $profile | @sh "table=\(.table.file | absolute)",
            @sh "by_duty=\(.table.responsibility) by_role=\(.table.role)",
            @sh "by_successor=\(.table.successor) by_change=\(.table.change)",
            @sh "holders=\(.holders.file | absolute) held_role=\(.holders.role)",
            @sh "held_by=\(.holders.holder) target=\(.target | absolute)",
            @sh "places=\(.places | absolute) work=\(.work | absolute)")' <"$profile") ||
        refuse "the profile $1 cannot be read as JSON"
    # jq quotes each value for the shell, so no text of a profile runs.
    eval "$values"
    [ -z "$other" ] ||
        refuse "the profile names the release $other, and this adapter is pinned to $RELEASE"
    [ -z "$fault" ] || refuse "the profile $1 holds $fault"

    [ -f "$binary" ] || refuse "no binary stands at $binary, the profile's field \`runtime.binary\`"
    found=$(sha256sum <"$binary") || refuse "the binary $binary cannot be read"
    [ "${found%% *}" = "$sum" ] ||
        refuse "the binary $binary has the sha256 ${found%% *}, and the profile states $sum for its build of $RELEASE"
    [ -z "$later" ] || refuse "the profile $1 holds $later"

    given=$work
    kept readlink -m -- "$places" && places=$out && kept readlink -m -- "$work" && work=$out ||
        refuse "a path of the profile $1 does not resolve"
    ! inside "$places" "$work" || refuse "the field \`places\`, $places, lies inside the field \`work\`, $work"
    outside 'the field `work`' "$given"
    ! inside "$own" "$places" || refuse "the profile's directory, $own, lies inside the field \`places\`, $places"
    outside "the profile's own file" "$1"
    outside 'the field `runtime.binary`' "$binary"
    outside 'the field `table.file`' "$table"
    outside 'the field `holders.file`' "$holders"
    outside 'the field `target`' "$target"
    # The first line of the binary's own word. A build of `main` behind the tag reads the same number,
    # so the word finds a binary of another release and proves no origin.
    wanted="factory-runtime ${RELEASE#v}"
    word=$("$binary" --version 2>/dev/null) || word=''
    word=${word%%"$NEWLINE"*}
    case $word in
    "$wanted" | "$wanted+"?*) ;;
    *) refuse "the binary $binary names itself \`$word\`, and this adapter wants \`$wanted\`" ;;
    esac
}

# Prints the cell under <column> of the one line of a tab-separated table, the text on the input,
# whose cell under <by> is <text>, compared as text; where there is no such one cell, or it is
# empty, it prints the cause and ends at 1.
cell() { # <file, by name alone> <by> <text> <column>
    TABLE=$1 BY=$2 TEXT=$3 COLUMN=$4 awk -F '\t' '
        NR == 1 {
            for (i = 1; i <= NF; i++) {
                if (($i "") == ENVIRON["BY"]) { by = i; bys++ }
                if (($i "") == ENVIRON["COLUMN"]) { column = i; columns++ }
            }
            next
        }
        bys == 1 && ($by "") == ENVIRON["TEXT"] { lines++; found = $column }
        END {
            if (bys != 1 || columns != 1) why = "has no one column " ENVIRON[bys != 1 ? "BY" : "COLUMN"]
            else if (lines != 1) why = "holds " lines + 0 " lines with " ENVIRON["TEXT"] " under " ENVIRON["BY"]
            else if (found == "") why = "holds nothing under " ENVIRON["COLUMN"] " for " ENVIRON["TEXT"]
            else { print found; exit }
            print "the table " ENVIRON["TABLE"] " " why
            exit 1
        }'
}

# Makes a directory of this run's own beside the request, removed at the run's end.
scratch() {
    mkdir -p -- "$home" && own_files=$(mktemp -d "$home/.run.XXXXXX") || refuse "$home cannot be written"
    trap 'rm -rf -- "$own_files"' EXIT
}

# Opens the request <id> for `deliver` and `bring`, and ends the run where its result stands.
open_request() { # <profile> <id>
    read_profile "$1"
    is_name "$2" || refuse "the id $2 is no name of 1 to 200 ASCII letters, digits, - and _"
    id=$2 home=$work/$2
    ! stands "$home/run/result.json" || {
        say "the update $id has ended; nothing is left to do"
        exit 0
    }
    [ -f "$home/request.json" ] || refuse "no request of $id stands at $home/request.json"
    scratch
    end=0
}

# Makes the holder's place the working directory. The place is a name of the profile's `places`, and
# one that is a link leads to another directory than the one of its name.
enter() { # <holder>
    cd -P -- "$places/$1" 2>/dev/null && kept pwd -P && [ "$out" = "$places/$1" ] || {
        say "the place $places/$1 is a link or no directory that opens; it is passed over" >&2
        [ $end -ne 0 ] || end=3
        false
    }
}

# The authority version that an instruction states.
version_of() { # <instruction>
    sed -n 's/^- authority: \([1-9][0-9]\{0,17\}\)$/\1/p' "$1"
}

# The authority version that a notice says the duty moved to.
moved_to() { # <notice>
    sed -n 's/^- moved to version: \([1-9][0-9]\{0,17\}\)$/\1/p' "$1"
}

# Whether a file at a former holder's name is the notice that the runtime leaves there, by the first
# line that part 4 of the contract gives it.
is_notice() { # <file>
    [ -n "$(sed -n '1s/^# Assignment moved on$/&/p' "$1")" ]
}

# Sets `highest` to the highest authority version that a file laid for the request states, whoever's
# file it is, a notice's by the version it names, and to 0 where none states one. A file that
# states no one authority counts for nothing and clears nothing: the function then ends at 1 behind
# the last file, with the first such file's path in `unstated`. An entry of the tree that cannot be
# read as the runtime lays it is handed, ahead of any open, as one line to <at an entry>: `refuse`
# ends the run there, and `:` goes on.
highest_laid() { # <at an entry>
    highest=0 unstated='' text=$own_files/laid.read tree=$home/run/assignments
    ! stands "$tree" || { [ -d "$tree" ] && [ -r "$tree" ] && [ -x "$tree" ]; } ||
        "$1" "$tree cannot be listed or searched; nothing of $id is delivered"
    for dir in "$home/run" "$tree/"*; do
        [ ! -d "$dir" ] || [ -x "$dir" ] || ! is_name "${dir##*/}" ||
            "$1" "$dir cannot be searched; nothing of $id is delivered"
    done
    for instruction in "$tree/"*/; do
        # A shell can leave a link that leads nowhere out of what a pattern gives.
        instruction=$instruction$id.md
        ! stands "$instruction" || is_plain "$instruction" ||
            "$1" "$instruction is a link or no regular file; nothing of $id is delivered"
        [ -f "$instruction" ] || continue
        # One read of the file, so that its kind and its version are of one edition of it.
        cat <"$instruction" >"$text" || : >"$text"
        n=$(version_of "$text") || n=''
        [ -n "$n" ] || ! is_notice "$text" || n=$(moved_to "$text") || n=''
        case $n in
        '' | *[!0-9]*) [ -n "$unstated" ] || unstated=$instruction ;;
        *) [ "$n" -le $highest ] || highest=$n ;;
        esac
    done
    [ -z "$unstated" ]
}

# The answer line of an instruction.
answer_line() { # <id> <holder> <n>
    printf 'factory-runtime answer --request %s --as %s --authority %s\n' "$1" "$2" "$3"
}

start() { # <profile> <responsibility> <id>
    read_profile "$1"
    is_name "$3" || refuse "the id $3 is no name of 1 to 200 ASCII letters, digits, - and _"
    duty=$2 id=$3 home=$work/$3
    # One read of each file, so that every cell is of one edition of it.
    [ -f "$table" ] && duties=$(cat <"$table") || refuse "no table that reads stands at $table"
    [ -f "$holders" ] && held=$(cat <"$holders") || refuse "no table that reads stands at $holders"
    role=$(printf '%s\n' "$duties" | cell "$table" "$by_duty" "$duty" "$by_role") || refuse "$role"
    next=$(printf '%s\n' "$duties" | cell "$table" "$by_duty" "$duty" "$by_successor") || refuse "$next"
    change=$(printf '%s\n' "$duties" | cell "$table" "$by_duty" "$duty" "$by_change") || refuse "$change"
    owner=$(printf '%s\n' "$held" | cell "$holders" "$held_role" "$role" "$held_by") || refuse "$owner"
    successor=$(printf '%s\n' "$held" | cell "$holders" "$held_role" "$next" "$held_by") || refuse "$successor"
    # jq writes another character for each byte that is no UTF-8 text.
    [ "$(jq -rn --arg change "$change" '$change')" = "$change" ] ||
        refuse "the cell of $table under $by_change for $duty cannot be carried as UTF-8 text"
    for holder in "$owner" "$successor"; do
        is_name "$holder" ||
            refuse "the holder $holder is no name of 1 to 200 ASCII letters, digits, - and _"
        # The longest authority that version_of reads; the substitution drops the line feed.
        line=$(answer_line "$id" "$holder" 999999999999999999)
        [ $((${#line} + 1)) -le $ANSWER_BYTES ] ||
            refuse "the answer line of $holder for $id can take $((${#line} + 1)) bytes, and \`bring\` takes at most $ANSWER_BYTES"
    done
    scratch
    jq --argjson version "$CONTRACT" --arg id "$id" --arg duty "$duty" --arg target "$target" \
        --arg change "$change" --arg owner "$owner" --arg successor "$successor" '
        {version: $version, id: $id, scope, responsibility: $duty, target: $target,
            change: $change, owner: $owner, successor: $successor}
        + (.deadlines[$duty] // . | {duty_deadline_seconds, deadline_seconds})
        + {result: "run/result.json"}' "$profile" >"$own_files/request" ||
        refuse "the request of $id could not be written"
    # The link publishes the request whole and replaces none that stands.
    ln -T -- "$own_files/request" "$home/request.json" 2>/dev/null ||
        cmp -s -- "$own_files/request" "$home/request.json" ||
        refuse "$home/request.json does not hold this request, and an id serves one request"
    rm -rf -- "$own_files"
    "$binary" request "$home/request.json"
    ended=$?
    [ $ended -eq 0 ] || {
        say "the runtime's request ended at status $ended" >&2
        exit 1
    }
}

# Copies the instruction to the name <file> of the working directory, a holder's place, by an
# exclusive create under a staging name of this run's own and a link, neither of which replaces an
# entry. The run removes the staging name where its own create made it and in no other case: a name
# that stands there, as a run that died can leave it, has the place passed over. Where <file>
# stands already it counts as delivered if a whole read that follows no link finds equal bytes.
# The copy's mode is 644 whatever the caller's umask, since its holder can be another user.
lay() { # <instruction> <file>
    staging=.$2.$$.staging made='' laid=1
    trouble=$(umask 022 && dd if="$1" of="$staging" bs=65536 conv=excl oflag=nofollow status=none 2>&1) &&
        made=1 laid=0
    # A write that failed is behind the create, a failed open is not.
    case $trouble in *'error writing'*) made=1 ;; esac
    [ -n "$made" ] || return 1
    [ $laid -ne 0 ] || ln -T -- "$staging" "$2" 2>/dev/null || laid=1
    rm -f -- "$staging" 2>/dev/null
    # No holder's copy has a name with a dot.
    [ $laid -eq 0 ] || { is_plain "$2" && bytes=$(wc -c <"$1") &&
        dd if="$2" of="$own_files/standing.read" bs=$((bytes + 1)) count=1 \
            iflag=fullblock,nofollow,nonblock status=none 2>/dev/null &&
        cmp -s -- "$own_files/standing.read" "$1"; }
}

deliver() { # <profile> <id>
    open_request "$1" "$2"
    # jq quotes a text for the shell as one word and a list as one word each member, so the two
    # are held to names, as `start` writes them, ahead of the eval and of every path they are a
    # part of, and no word of a request's file runs.
    pair=$(jq -rs 'def name: type == "string" and (length | . > 0 and . < 201) and explode
            - ("-0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz" | explode) == [];
        select(length == 1) | .[0] | objects | select([.owner, .successor] | all(name))
        | @sh "owner=\(.owner) successor=\(.successor)"' "$home/request.json") && [ -n "$pair" ] ||
        refuse "$home/request.json cannot be read, or holds no one JSON object whose owner and successor are names of 1 to 200 ASCII letters, digits, - and _"
    eval "$pair"
    # The copies come ahead of the listing, so a copy that a later version overtook is not carried.
    for holder in "$owner" "$successor"; do
        ! is_plain "$home/run/assignments/$holder/$id.md" ||
            cp -- "$home/run/assignments/$holder/$id.md" "$own_files/$holder" ||
            refuse "the instruction of $holder cannot be copied"
    done
    # A notice, whose form part 4 of the contract states, counts by the version it names: a copy of
    # a former holder's instruction taken a moment ahead of the notice that replaces it is below
    # that version and is not carried, also while the next holder's instruction is not laid yet.
    highest_laid refuse || refuse "$unstated states no one authority; nothing of $id is delivered"
    mkdir -p -- "$home/delivered" || refuse "$home/delivered cannot be written"
    for holder in "$owner" "$successor"; do
        [ -f "$own_files/$holder" ] && n=$(version_of "$own_files/$holder") || continue
        [ -n "$n" ] && [ "$n" -ge $highest ] || continue
        [ ! -e "$home/delivered/$holder.$n" ] && enter "$holder" || continue
        if lay "$own_files/$holder" "$id.$n.md"; then
            printf '' >"$home/delivered/$holder.$n" || refuse "the receipt of $holder's delivery cannot be written"
            say "delivered $places/$holder/$id.$n.md"
        elif [ -z "$made" ]; then
            say "$places/$holder/$staging stands or cannot be made; the place is passed over" >&2
            end=3
        else
            say "$places/$holder/$id.$n.md holds another entry or cannot be written; it is passed over" >&2
            end=3
        fi
    done
    exit $end
}

bring() { # <profile> <id>
    open_request "$1" "$2"
    mkdir -p -- "$home/brought" || refuse "$home/brought cannot be written"
    # Read once, ahead of every call of `answer`: the laid versions only rise, so the runtime counts
    # no answer under a lower version than one that stood laid at this read, and the line of such
    # an answer says so. A laid file that states no one authority, or that cannot be read as laid,
    # stops no answer and clears no count of the others; `deliver` names that file at status 3.
    highest_laid : || :
    for receipt in "$home/delivered/"*; do
        [ -e "$receipt" ] || continue
        receipt=${receipt##*/}
        holder=${receipt%.*} n=${receipt##*.} file=$id.${receipt##*.}.answer
        [ ! -e "$home/brought/$receipt" ] && enter "$holder" && stands "$file" || continue
        answer_line "$id" "$holder" "$n" >"$own_files/line" || refuse "$own_files cannot be written"
        cause='' wants=''
        if ! is_plain "$file"; then
            cause='is a link or no regular file'
        elif ! dd if="$file" of="$own_files/answer" bs=$((ANSWER_BYTES + 1)) count=1 \
            iflag=fullblock,nofollow,nonblock status=none 2>/dev/null; then
            cause='cannot be read'
        elif [ "$(wc -c <"$own_files/answer")" -gt $ANSWER_BYTES ]; then
            cause="holds more than $ANSWER_BYTES bytes"
        elif ! cmp -s -- "$own_files/line" "$own_files/answer"; then
            cause='does not hold the answer line of the delivered instruction'
            # The line that is wanted is the adapter's own text, and no byte of the holder's file.
            wants="; it wants $(answer_line "$id" "$holder" "$n") and one line feed"
        fi
        [ -z "$cause" ] || {
            say "$places/$holder/$file $cause; it is passed over$wants" >&2
            end=4
            continue
        }
        cd -- "$home" || refuse "$home does not open"
        timeout -k $KILL_SECONDS $ANSWER_SECONDS "$binary" answer --request "$id" --as "$holder" --authority "$n"
        ended=$?
        case $ended in
        0) ;;
        # The bound's own process is killed with the call that ignores its first signal, and a shell
        # reports that as 128 or as 256 above the signal's number.
        124 | 137 | 265)
            say "the runtime's answer did not end inside its bound, TERM at $ANSWER_SECONDS seconds and KILL $KILL_SECONDS seconds behind it" >&2
            exit 1
            ;;
        *)
            say "the runtime's answer ended at status $ended" >&2
            exit 1
            ;;
        esac
        printf '' >"$home/brought/$receipt" || refuse "the receipt of $holder's answer cannot be written"
        stale=''
        ! [ "$n" -lt "$highest" ] 2>/dev/null ||
            stale="; it counts for nothing, since authority $highest is laid for the request"
        say "brought the answer of $holder to the request $id under authority $n$stale"
    done
    exit $end
}

case ${1:-}:$# in
version:1) say "version $VERSION, pinned to the release $RELEASE with its contract's version $CONTRACT" ;;
start:4) start "$2" "$3" "$4" ;;
deliver:3) deliver "$2" "$3" ;;
bring:3) bring "$2" "$3" ;;
*) usage ;;
esac
