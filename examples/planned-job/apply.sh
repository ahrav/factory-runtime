#!/bin/sh
# The applier of a planned job: it starts the driver of a plan where the plan has work left and no
# driver runs. It reads its instruction, the first word, and writes its evidence, Markdown, to the
# second word. The instruction's list items "- request: <id>", "- target: <directory>" and
# "- authority: <n>" name the request, the job's directory and the authority version, and
# "- change: <change>" the change; an instruction with no change is an install.
#
# The job's directory holds two programs of the factory. `driver` runs the plan to its end: it
# holds the file descriptor 9 open until it ends and hands it to no process of its own. `state`
# prints the plan's next step as one JSON object on one line. Its first field, `action`, is one
# word: `done` where the plan is closed, `stopped`, `stuck` or `wait` where no work is left that an
# agent can do, and any other word where work is left.
#
# Beside them the applier keeps, for each request id, the highest version it admitted, in the file
# <id>.authority (none reads as 0), and takes an exclusive flock of job.lock for its whole run.
# Under that lock a lower version than the stored one ends it at status 3 and starts nothing. A
# version above 0 is written to a file of its own, synced and renamed onto <id>.authority, and an
# install ends there. A stored file holds one to eighteen digits and one line feed, as an applier
# writes them, byte for byte: any other content, as that of a file that was cut short or one with
# a NUL byte, ends the applier at status 1 with nothing written and nothing started.
#
# An application starts nothing where a driver holds driver.lock or the plan has ended. Else it
# starts `driver` in a session of its own, so that the runtime's signal to the applier's process
# group leaves it running, with driver.lock held on descriptor 9 and its output behind what
# driver.log holds. It ends at status 0 once that lock is held or the plan has ended, and at status
# 1 where the driver ended at once with work left. The kernel frees driver.lock at the driver's
# end, whatever ended it, so a driver that died leaves no mark that keeps the next one out.
#
# An instruction that names no request, target or version, a request id outside ASCII letters,
# digits, - and _, a version that is no whole number of at most 18 digits, or a job's directory
# that lacks one of the two programs ends it at status 2 with no evidence. It calls no model and
# reaches no network; the driver does both.
set -eu

instruction=$1
evidence=$2

# How often, 0.2 seconds apart, the applier looks for the lock of a driver it started.
LOOKS=50

# The values of the instruction's list items "- <name>: <value>", the first item of each name.
unset id target change authority
while LC_ALL=C IFS= read -r item || [ -n "$item" ]; do
    case $item in
    '- request: '*) [ -n "${id+set}" ] || id=${item#'- request: '} ;;
    '- target: '*) [ -n "${target+set}" ] || target=${item#'- target: '} ;;
    '- change: '*) [ -n "${change+set}" ] || change=${item#'- change: '} ;;
    '- authority: '*) [ -n "${authority+set}" ] || authority=${item#'- authority: '} ;;
    esac
done <"$instruction" || true
id=${id-} target=${target-} change=${change-} authority=${authority-}
if [ -z "$id" ] || [ -z "$target" ] || [ -z "$authority" ]; then
    echo "apply.sh: the instruction names no request, target or version" >&2
    exit 2
fi
case $id in *[!A-Za-z0-9_-]*)
    echo "apply.sh: the request id $id holds a character outside A-Z a-z 0-9 - _" >&2
    exit 2
    ;;
esac
case $authority in *[!0-9]* | ???????????????????*)
    echo "apply.sh: the version $authority is no whole number of at most 18 digits" >&2
    exit 2
    ;;
esac
for program in driver state; do
    if [ ! -f "$target/$program" ] || [ ! -x "$target/$program" ]; then
        echo "apply.sh: $target/$program is no program that this user can run" >&2
        exit 2
    fi
done

# The lock stands from here to the applier's end, held by file descriptor 8.
exec 8>>"$target/job.lock"
flock 8

store_file=$target/$id.authority
if [ -e "$store_file" ] || [ -L "$store_file" ]; then
    # The dot keeps the line feeds that the shell drops at the end of a command's output, and
    # `cat -v` writes a NUL byte, which the shell drops as well, as text that is no digit: a
    # store that is not one line with its line feed, as one cut inside its number, is refused.
    stored=$(cat -v -- "$store_file" && echo .) || exit 1
    lf='
'
    case ${stored%"$lf."} in "$stored" | *"$lf"*)
        echo "apply.sh: the stored version at $store_file is not one line with its line feed" >&2
        exit 1
        ;;
    esac
    stored=${stored%"$lf."}
else
    stored=0
fi
case $stored in '' | *[!0-9]* | ???????????????????*)
    echo "apply.sh: the stored version at $store_file is no whole number: $stored" >&2
    exit 1
    ;;
esac
if [ "$authority" -lt "$stored" ]; then
    printf '# Refused\n\nThe job holds a higher version for request %s; no driver was started.\n\n- stated: %s\n- stored: %s\n' \
        "$id" "$authority" "$stored" >"$evidence"
    exit 3
fi
if [ "$authority" -gt 0 ]; then
    staged=$(mktemp "$target/.authority-stage.XXXXXXXX")
    trap 'rm -f -- "$staged"' EXIT
    printf '%s\n' "$authority" | dd of="$staged" conv=fsync status=none
    mv -fT -- "$staged" "$store_file"
    trap - EXIT
    sync "$store_file" "$target"
fi
if [ -z "$change" ]; then
    printf '# Install\n\nThe job holds version %s for request %s.\n' "$authority" "$id" >"$evidence"
    exit 0
fi

# Whether a driver runs: it holds driver.lock. flock ends at 1 for a lock that another process
# holds and above 1 for a fault, which ends the applier.
runs() {
    held=0
    flock -n -s "$target/driver.lock" true || held=$?
    case $held in
    0) return 1 ;;
    1) return 0 ;;
    *)
        echo "apply.sh: the lock at $target/driver.lock could not be read" >&2
        exit 1
        ;;
    esac
}

# Reads the plan's next step into `action`, and says whether the plan has ended.
ended() {
    text=$(cd "$target" && ./state </dev/null) || {
        echo "apply.sh: $target/state failed" >&2
        exit 1
    }
    action=$(printf '%s\n' "$text" | sed -n '1s/^[[:space:]]*{[[:space:]]*"action"[[:space:]]*:[[:space:]]*"\([a-z-]*\)".*/\1/p')
    case $action in
    '')
        echo "apply.sh: $target/state names no action: $text" >&2
        exit 1
        ;;
    done | stopped | stuck | wait) return 0 ;;
    *) return 1 ;;
    esac
}

if runs; then
    printf '# Application\n\nA driver of the job at `%s` runs already; none was started.\n' "$target" >"$evidence"
    exit 0
fi
if ended; then
    printf '# Application\n\nThe plan of the job at `%s` has ended with `%s`; no driver was started.\n' \
        "$target" "$action" >"$evidence"
    exit 0
fi
next=$action

# The shell behind setsid takes the lock ahead of the driver, in the session that the driver keeps.
# shellcheck disable=SC2016 # The inner shell reads $1.
setsid sh -c 'cd "$1" && exec 9>>driver.lock && flock -w 5 9 && exec ./driver' driver "$target" \
    </dev/null >>"$target/driver.log" 2>&1 8>&- &
looks=0
until runs; do
    if ended; then
        printf '# Application\n\nStarted a driver of the job at `%s`, which has ended with the plan at `%s`.\n' \
            "$target" "$action" >"$evidence"
        exit 0
    fi
    looks=$((looks + 1))
    if [ "$looks" -ge "$LOOKS" ]; then
        echo "apply.sh: the driver at $target ended with work left; driver.log holds what it printed" >&2
        exit 1
    fi
    sleep 0.2
done
printf '# Application\n\nStarted a driver of the job at `%s`, whose next step was `%s`.\n' "$target" "$next" >"$evidence"
