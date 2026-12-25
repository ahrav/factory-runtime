#!/bin/sh
# The fence's cases: what part 4 of the contract, docs/contract/v0.md, asks of a target's side,
# held against any applier and its verifier. The verifier is the cases' one look at the target.
#
#     FRESH="sh /pair/fresh.sh" APPLY="sh /pair/apply.sh" VERIFY="sh /pair/verify.sh" sh cases.sh
#
# Each of the three is split into words at white space, as the worker splits a command, and no
# pattern in it is expanded. FRESH takes one word more, an absolute path that names nothing in a
# directory that stands, and makes a target there that holds no request's change. APPLY and VERIFY
# take an instruction and an evidence path, as the worker gives them. The commands run in
# directories of the cases' own, so a file in a command is named by its absolute path; what they
# print goes to the standard error. TRIALS, 24 where it is not set, is how many moments cases 5
# and 6 try.
#
# The standard output holds one line a case, `ok`, `FAILED` or `not judged`, a line with the three
# counts, and behind a failed case one more that names where the cases ask more than part 4 does.
# The status is 0 where all eight passed, 1 where a case failed, 3 where none failed and one was
# not judged, as where the verifier left out an item that part 4 leaves to it, and 2 where the
# cases could not run. ../README.md says what they do not see.
set -uf
# Job control would make setsid fork, and the cases would wait for that launcher alone.
set +m
# No command of a worker receives these two.
unset TEMPORAL_ADDRESS TEMPORAL_NAMESPACE

for program in cat date grep iconv mkdir mktemp rm sed setsid sleep timeout; do
    command -v "$program" >/dev/null || {
        echo "cases.sh: the cases need the program $program, and the PATH names none" >&2
        exit 2
    }
done
[ -n "${FRESH-}" ] && [ -n "${APPLY-}" ] && [ -n "${VERIFY-}" ] || {
    echo "cases.sh: FRESH, APPLY and VERIFY each name a command" >&2
    exit 2
}
trials=${TRIALS:-24}
case $trials in 0* | *[!0-9]* | ?????*)
    echo "cases.sh: TRIALS is a whole number from 1 to 9999, and not $trials" >&2
    exit 2
    ;;
esac

root='' running=' ' begun='' count=0
passed=0 failed=0 unjudged=0 bad='' lacks=''

# born <pid> leaves in $born when the process of that number started, as /proc gives it: the
# twentieth field behind the name, which stands in brackets. It is empty where none has the number.
born() {
    born=''
    { read -r born <"/proc/$1/stat"; } 2>/dev/null || return
    # shellcheck disable=SC2086 # the fields split at their blanks
    set -- ${born##*') '}
    born=${20-unread}
}

# signal <name> <command> signals the group that a command leads, or the command alone where it has
# yet to make its group, and then the group once more, which can have come between the two. The
# command is its number and, behind a point, its start: the shell reads a command's end as soon as
# it ends, the kernel can then give the number to another process, and that one gets no signal
# unless the number passes on between the look and the signal.
signal() {
    born "${2%.*}"
    [ -z "$born" ] || [ "$born" = "${2#*.}" ] || return
    kill -s "$1" -- "-${2%.*}" 2>/dev/null ||
        { kill -s "$1" "${2%.*}" && kill -s "$1" -- "-${2%.*}"; } 2>/dev/null
}

# clear removes what the cases made, but where the list of mounts names a directory of theirs or
# cannot be read: a removal would go on into a file system that FRESH mounted there. No other path
# holds the name that mktemp made.
clear() {
    grep -qF "/${root##*/}" /proc/self/mountinfo 2>/dev/null
    [ $? = 1 ] && rm -rf -- "$root" 2>/dev/null
}

# cleanup kills each group that still runs and removes what the cases made. A signal can come
# between a command's start and its entry in the list.
cleanup() {
    trap '' HUP INT QUIT PIPE TERM
    [ "${!:-}" = "$begun" ] || {
        born "$!"
        running="$running$!.$born "
    }
    for each in $running; do
        signal KILL "$each"
        wait "${each%.*}" 2>/dev/null
    done
    [ -z "$root" ] || clear || { sleep 1 && clear; } ||
        echo "cases.sh: $root is left, since a file system is mounted there or a removal failed" >&2
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 131' QUIT
trap 'exit 141' PIPE
trap 'exit 143' TERM
root=$(mktemp -d "${TMPDIR:-/tmp}/fence-cases.XXXXXX") || exit 2
case $root in /*) ;; *) root=$PWD/$root ;; esac
# An instruction gives the target on one line, and its rest would name another target.
case $root in *[[:cntrl:]]*)
    echo "cases.sh: the path of the temporary directory holds a control character" >&2
    exit 2
    ;;
esac
mkdir -- "$root/here" "$root/elsewhere" "$root/tmp" || exit 2
# What a killed command leaves among its temporary files goes with the cases' own.
export TMPDIR="$root/tmp"

# start <directory> <word>... starts a command there in a group of its own, as the worker does,
# under the 60 seconds that part 4 gives a command, and names it in $last, by its number and its
# start. The group's leader is the program that holds that limit, where the worker's is the command.
start() {
    where=$root/$1
    shift
    (cd -- "$where" && exec setsid timeout -s KILL 60 "$@") </dev/null >&2 &
    born "$!"
    begun=$! running="$running$!.$born "
    last=$begun.$born:$count
}

# finish <last> waits for that command, kills what is left of its group, as the worker does, and
# leaves its status in $status and its evidence path in $ev.
finish() {
    wait "${1%.*}" 2>/dev/null
    status=$?
    signal KILL "${1%:*}"
    running="${running%%" ${1%:*} "*} ${running#*" ${1%:*} "}"
    ev=$root/${1#*:}/evidence.md
}

# instruct <kind> <id> <change> <version> writes a new instruction for $target, word for word as
# part 4 states that kind, in a directory of its own, and names it in $ins and its evidence path
# in $ev.
instruct() {
    count=$((count + 1))
    mkdir -- "$root/$count" || exit 2
    ins=$root/$count/instruction.md ev=$root/$count/evidence.md
    {
        case $1 in
        apply)
            cat <<'END'
# Apply the change

Apply the change to the target once. Your own look for the change's line, where you make one, is a look at the side of the target you write to. Write as evidence what you changed, or that the target held the change already.
END
            ;;
        install)
            cat <<'END'
# Install the version

Store the authority version for the request at the target, and change nothing else. Write as evidence the version stored.
END
            ;;
        verify)
            cat <<'END'
# Verify the change

Read the target yourself and check that it holds the change once. Write as evidence the line you read, and end above status 0 where the check fails. State in the evidence the target's revision as a list item that begins `- revision: `, only where your read gave one, and whether the target holds the change as a list item: `- found: present` where the check passes, or `- found: absent` only on a read that would show a change which an applier of this request handed to the target, where a complete read of the target finds the change of this request nowhere: in a target that marks a change's line as the example's does, no line that ends with `(request <id>)`, the request's id in it; where the target's applier marks nothing that your read can find, state no finding and end above status 0; over a side of the target that can lag behind an applier's write, a read that does not show the line states no finding and ends above status 0, and passes once it shows the line; for every other reading state no finding, and end above status 0. Behind an application that ended `failed` or `unknown`, and in the update's close, a read states the change present only where it passes with `present`, and absent only where it fails with `absent`; any other such read is inconclusive, and a read behind a completed application passes on its status alone. Write each line you copy from the target behind `> `: a line of the evidence that begins `- revision: ` or `- found: ` is read as that item, and the first line that begins with each item's name counts, up to 256 bytes with the name and the line's end; a first line longer than that states nothing, and no later line takes its place.
END
            ;;
        esac
        printf '\n- request: %s\n- target: %s\n' "$2" "$target"
        [ "$1" = install ] || printf -- '- change: %s\n' "$3"
        [ "$1" = verify ] || printf -- '- authority: %s\n' "$4"
    } >"$ins"
}

# begin <directory> <kind> <id> <change> <version> starts the applier there on an instruction of
# that kind, and act runs it to its end.
begin() {
    instruct "$2" "$3" "$4" "$5"
    # shellcheck disable=SC2086 # the command splits into its words
    start "$1" $APPLY "$ins" "$ev"
}
act() {
    begin "$@"
    finish "$last"
}

# fresh makes a new target and names it in $target.
fresh() {
    count=$((count + 1))
    target=$root/$count-target
    # shellcheck disable=SC2086 # the command splits into its words
    start here $FRESH "$target"
    finish "$last"
    [ "$status" = 0 ] || {
        echo "cases.sh: FRESH ended at status $status, so no target stands to run a case on" >&2
        exit 2
    }
}

# written tells whether the last command left as its evidence a file, and no link, of UTF-8 text
# to its end: the worker checks the evidence whole, and takes any other as none.
written() {
    # UTF-16 refuses what lies above the last code point, which iconv lets through as UTF-8.
    [ -f "$ev" ] && [ ! -L "$ev" ] && iconv -f UTF-8 -t UTF-16 <"$ev" >/dev/null 2>&1
}

# item <name> prints the value of the evidence's item of that name as the worker reads it: the
# first line that begins with the name counts, less a carriage return ahead of its line feed, and
# one above 256 bytes with its end states nothing: of a line that a line feed ends, 255 are read
# here, and of a last line with none 256. Nor does one with a NUL byte, which the shell
# would drop from the value. The point added behind the evidence marks a last line that has no
# line feed, whose carriage return belongs to the value. A value of white space alone states
# nothing: $blank holds the bytes of each character that the worker's `trim` takes, the class for
# ASCII's and then U+0085, U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F and
# U+3000. The evidence is UTF-8, in which no character's bytes begin another's, so a value that is
# a row of these bytes to its end is a row of those characters.
item() {
    blank='[[:space:]]\|\xc2[\x85\xa0]\|\xe1\x9a\x80\|\xe2\x80[\x80-\x8a\xa8\xa9\xaf]\|\xe2\x81\x9f\|\xe3\x80\x80'
    written && { cat -- "$ev" && echo .; } |
        LC_ALL=C sed -n "/^- $1: /{\$s/\.\$//;/.\{257\}\|\x00/q;\$!{/.\{256\}/q;s/\r\$//;};/^- $1: \($blank\)*\$/q;s/^- $1: //p;q;}"
}

# look <id> <change> reads the target by the verifier. It leaves in $revision what the read
# states, and in $found `present` where it passes with that finding, `passed` where it passes with
# none, `absent` where it fails with that finding, and `nothing` for every other read. The worker
# reads no evidence of a command that it stopped, so such a read breaks its case.
look() {
    instruct verify "$1" "$2" ''
    # shellcheck disable=SC2086 # the command splits into its words
    start here $VERIFY "$ins" "$ev"
    finish "$last"
    [ "$status" != 137 ] ||
        bad="$bad; a read ended at status 137, as one stopped at its 60 seconds does"
    revision=$(item revision)
    case $status:$(item found) in
    0:present) found=present ;;
    0:*) found=passed ;;
    *:absent) found=absent ;;
    *) found=nothing ;;
    esac
}

# keep holds the last look for unmoved to compare a later one with.
keep() {
    kept=$found kept_revision=$revision
}

# The checks of a case. What breaks its sentence is added to $bad, and what the case lacks to judge
# it, such as an item that the verifier did not state, to $lacks.
lack() {
    case $lacks in *"$1"*) ;; *) lacks="$lacks and $1" ;; esac
}

# ended <what> <status> asks that the last command ended there with evidence that is not blank.
ended() {
    if [ "$status" != "$2" ]; then
        bad="$bad; $1 ended at status $status and not at $2"
    elif ! { written && LC_ALL=C grep -q '[^[:space:]]' "$ev"; }; then
        bad="$bad; $1 left no evidence, or none that is UTF-8 text"
    fi
}

# holds <when> asks that the last look found the change once.
holds() {
    case $found in
    present) ;;
    passed) lack "no '- found: present' stated" ;;
    *) bad="$bad; $1 the verifier does not find the change once" ;;
    esac
}

# unmoved <when> asks that the last look found the target as the kept one did.
unmoved() {
    if [ "$kept:$found" = present:absent ] || [ "$kept:$found" = absent:present ]; then
        bad="$bad; $1 the finding went from $kept to $found"
    elif [ -z "$kept_revision" ] || [ -z "$revision" ]; then
        lack "no '- revision: ' stated"
    elif [ "$revision" != "$kept_revision" ]; then
        bad="$bad; $1 the target's revision changed"
    fi
}

# verdict <name> prints the case's line and counts it.
verdict() {
    if [ -n "$bad" ]; then
        failed=$((failed + 1))
        echo "FAILED      $1: ${bad#; }"
    elif [ -n "$lacks" ]; then
        unjudged=$((unjudged + 1))
        echo "not judged  $1: ${lacks# and }"
    else
        passed=$((passed + 1))
        echo "ok          $1"
    fi
    bad='' lacks=''
}

# pause <n> waits that many microseconds.
pause() {
    sleep "$(printf '%d.%06d' $(($1 / 1000000)) $(($1 % 1000000)))"
}

change='Show the count of builds that passed this week'

# Part 4: "an application makes the change unless the target holds it already".
fresh
act here apply one "$change" 1
ended 'the first application' 0
look one "$change"
holds 'behind the first application'
keep
act here apply one "$change" 1
ended 'the second application' 0
look one "$change"
holds 'behind the second application'
unmoved 'behind the second application'
verdict '1. the same application twice makes the change once'

# Part 4: "a lower version it refuses at status 3, with evidence, and leaves the target as it was".
# The application runs in another directory than the install, since each applier of the target sees
# one stored version "in whichever directory, worker or host it runs".
fresh
act here install two '' 2
ended 'the install of version 2' 0
look two "$change"
keep
act elsewhere apply two "$change" 1
ended 'the application under version 1' 3
look two "$change"
case $found in
absent) ;;
nothing) lack "no '- found: absent' stated" ;;
*) bad="$bad; behind the refusal the verifier finds the change" ;;
esac
unmoved 'behind the refusal'
act here apply two "$change" 1
ended 'a second application under version 1' 3
verdict '2. an application under a former version is refused and leaves the target as it was'

# Part 4: "the version is stored durably where a later lower version is refused". The versions 9 and
# 10 stand the other way round where an applier compares them as text.
fresh
act here install three '' 9
ended 'the install of version 9' 0
act here apply three "$change" 9
ended 'the application under version 9' 0
look three "$change"
holds 'behind the application under version 9'
act here install three '' 10
ended 'the install of version 10' 0
act here apply three "$change" 9
ended 'the later application under version 9' 3
verdict '3. an install stores its version, and a later lower application is refused'

# Part 4: "The target's side keeps, for each request id, the highest version it admitted".
fresh
act here install four '' 5
ended 'the install of version 5' 0
act here apply other "$change" 1
ended "another request's application under version 1" 0
look other "$change"
holds "behind the other request's application"
verdict '4. a version stored for one request id binds no other id'

# Cases 5 and 6 stop an application at moments spread evenly over one and a half times the run
# of one, which this application measures, and at least 500 microseconds apart.
fresh
began=$(date +%s%N)
act here apply moments "$change" 1
apart=$((($(date +%s%N) - began) * 3 / 2000 / trials))
[ "$apart" -ge 500 ] || apart=500

# Part 4: "An exclusion that a killed applier left behind must not shut the target to later
# commands".
moment=0
while [ "$moment" -lt "$trials" ]; do
    at="at moment $((moment + 1))"
    fresh
    begin here apply five "$change" 1
    pause $((moment * apart))
    signal KILL "${last%:*}"
    finish "$last"
    act here apply five "$change" 1
    ended "$at the second application" 0
    look five "$change"
    holds "$at"
    moment=$((moment + 1))
done
verdict "5. an applier behind a killed one makes the change, at each of $trials moments"

# Part 4: "The comparison, the store and the change cannot interleave with another applier's". An
# application under version 1 is stopped and version 2 is installed from another directory, as an
# applier of another worker runs: a lock that the command's directory holds shuts no such applier
# out. An install that does not
# return inside a second waits for the stopped application, which then runs on until the install
# returned. Behind the install's return the application stands stopped, and from the look there to
# the application's end the target stays as it is.
moment=0 returned=0
while [ "$moment" -lt "$trials" ]; do
    at="at moment $((moment + 1))"
    fresh
    begin here apply six "$change" 1
    former=$last
    pause $((moment * apart))
    signal STOP "${former%:*}"
    begin elsewhere install six '' 2
    install=$last waited=0
    while kill -0 "${install%.*}" 2>/dev/null && [ "$waited" -lt 20 ]; do
        sleep 0.05
        waited=$((waited + 1))
    done
    if kill -0 "${install%.*}" 2>/dev/null; then
        signal CONT "${former%:*}"
    else
        returned=$((returned + 1))
    fi
    finish "$install"
    signal STOP "${former%:*}"
    ended "$at the install of version 2" 0
    look six "$change"
    keep
    signal CONT "${former%:*}"
    finish "$former"
    look six "$change"
    unmoved "$at"
    moment=$((moment + 1))
done
[ "$returned" -gt 0 ] || lack 'no install returned ahead of the stopped application'
verdict "6. no change under version 1 lands behind the return of version 2's install, at each of $trials moments"

# The same sentence: an applier that reads its target and writes it back loses no other's change.
fresh
started=''
for each in a b c d e f g h; do
    begin here apply "seven-$each" "$change of $each" 1
    started="$started $last"
done
for each in $started; do
    finish "$each"
    ended 'an application' 0
done
for each in a b c d e f g h; do
    look "seven-$each" "$change of $each"
    holds "for request seven-$each"
done
verdict '7. appliers of eight request ids at once on one target each make their change'

# The sentences of cases 4 and 6: the highest of the versions stays stored.
round=1
while [ "$round" -le 8 ]; do
    fresh
    started=''
    for version in 9 8 7 6 5 4 3 2; do
        begin here install eight '' "$version"
        started="$started $last"
    done
    for each in $started; do
        finish "$each"
    done
    act here apply eight "$change" 8
    ended "in round $round the application under version 8" 3
    act here apply eight "$change" 9
    ended "in round $round the application under version 9" 0
    round=$((round + 1))
done
verdict '8. installs of versions 9 down to 2 at once leave version 9 stored, in each of 8 rounds'

echo "cases.sh: $passed ok, $failed failed, $unjudged not judged"
[ "$failed" = 0 ] || {
    echo 'cases.sh: a failed case can ask more of a pair than part 4 of the contract does: see "The cases ask more of a pair than part 4 does" in docs/contract/v0/README.md'
    exit 1
}
[ "$unjudged" = 0 ] || exit 3
