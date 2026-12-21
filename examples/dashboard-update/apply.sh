#!/bin/sh
# The example's applier. It reads its instruction, the first word, and writes its evidence,
# Markdown, to the second word. The instruction's list items "- request: <id>",
# "- target: <directory>" and "- authority: <n>" name the request, the target and the authority
# version, and "- change: <change>" the change; an instruction with no change is an install.
#
# Beside dashboard.md the target keeps, for each request id, the highest version the applier
# admitted, in the file <id>.authority (none reads as 0). The applier takes an exclusive flock
# of dashboard.lock beside them, which the kernel releases once no process of its holder holds
# the file open, so a killed holder leaves no lock behind. Under that lock it compares the
# instruction's version with the stored one: a lower one ends it at status 3, with evidence of
# both versions, and leaves the target and the stored version as they were. Else, for a version
# above 0, it writes the version anew in a file of its own, renames it onto <id>.authority, and
# syncs that file and its
# name in the target directory, a failed write, rename or sync failing the applier; an install
# then ends at status 0, and an application appends the line
# "- <change> (request <id>)" to dashboard.md unless a line that ends with "(request <id>)"
# stands there already, so applying twice changes the target once, and ends at status 0. The
# names dashboard.lock, <id>.authority and those that begin .authority-stage. in the target
# directory are the applier's own: no request, result or record's file may take one.
#
# An instruction that names no request, target or version, a request id outside ASCII letters,
# digits, - and _, a version that is no whole number of at most 18 digits, a target with no
# dashboard.md, or an application over a dashboard.md that holds a NUL byte ends it at status 2
# with no evidence, and a stored version that is no whole number, or a failed listing of the
# target or read of the stored version, ends it at status 1 with nothing written. It calls
# no model and reaches no network. A marker immediately before a
# trailing carriage return matches the "(request <id>)" suffix.
#
# An append removes no line that another writer added. A kill between the store and the append
# leaves the dashboard as it was, under the stored version. A last line with no newline that
# ends with no marker, holds more than "- " and is a prefix of the request's line is an append
# that a kill cut: the next application completes it in place.
set -eu

instruction=$1
evidence=$2

# The value of the instruction's list item "- <name>: <value>".
field() {
    sed -n "s/^- $1: //p" "$instruction" | head -n 1
}

id=$(field request)
target=$(field target)
change=$(field change)
authority=$(field authority)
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
dashboard=$target/dashboard.md
# The dashboard is a regular file of the target: one that is a symbolic link is refused, so
# the append reaches no file that a link names.
if [ -L "$dashboard" ]; then
    echo "apply.sh: the dashboard at $dashboard is a symbolic link" >&2
    exit 2
fi
if [ ! -f "$dashboard" ]; then
    echo "apply.sh: no dashboard at $dashboard" >&2
    exit 2
fi

# The lock stands from here to the applier's end, held by file descriptor 9.
exec 9>>"$target/dashboard.lock"
flock 9

# The stored version is read where a listing of the target names it, and a failed listing or
# read fails the applier with nothing written: no failed look reads as version 0 (panel round 2,
# C34). The listing quotes no name, whatever QUOTING_STYLE the caller's environment holds.
store_file=$target/$id.authority
names=$(QUOTING_STYLE=literal ls -A -- "$target") || exit 1
stored=0
case "
$names
" in *"
$id.authority
"*)
    stored=$(cat -- "$store_file")
    ;;
esac
case $stored in '' | *[!0-9]* | ???????????????????*)
    echo "apply.sh: the stored version at $store_file is no whole number: $stored" >&2
    exit 1
    ;;
esac
if [ "$authority" -lt "$stored" ]; then
    printf '# Refused\n\nThe target holds a higher version for request %s; it is left as it was.\n\n- stated: %s\n- stored: %s\n' \
        "$id" "$authority" "$stored" >"$evidence"
    exit 3
fi
if [ "$authority" -gt 0 ]; then
    # Each admitted run writes the version anew, in a file that mktemp makes for it alone, and
    # renames that file onto the stored file's own name: the run's syncs cover a write it made,
    # and no file this run did not make is written or moved. dd writes and syncs the new file
    # through one descriptor, and ends above 0 where the sync fails.
    staged=$(mktemp "$target/.authority-stage.XXXXXXXX")
    trap 'rm -f -- "$staged"' EXIT
    printf '%s\n' "$authority" | dd of="$staged" conv=fsync status=none
    mv -fT -- "$staged" "$store_file"
    trap - EXIT
    sync "$store_file" "$target"
fi

if [ -z "$change" ]; then
    printf '# Install\n\nThe target holds version %s for request %s.\n' "$authority" "$id" >"$evidence"
    exit 0
fi

# The shell drops a NUL byte from a command's output, so a dashboard that holds one is refused
# ahead of any reading of its text. The comparison streams, and a failed tr or cmp refuses as
# well.
# shellcheck disable=SC2094 # tr and cmp both only read the dashboard.
if ! tr -d '\000' <"$dashboard" | cmp -s - "$dashboard"; then
    echo "apply.sh: the dashboard at $dashboard holds a NUL byte, or could not be read" >&2
    exit 2
fi

marker="(request $id)"
held=$(MARKER=$marker awk '
    BEGIN { n = length(ENVIRON["MARKER"]) }
    { sub(/\r$/, "") }
    length($0) >= n && substr($0, length($0) - n + 1) == ENVIRON["MARKER"] { count++ }
    END { print count + 0 }
' "$dashboard")

if [ "$held" -gt 0 ]; then
    printf '# Application\n\nThe dashboard at `%s` holds a line for request %s already; it is left as it was.\n' \
        "$dashboard" "$id" >"$evidence"
    exit 0
fi

# A file whose last line has no newline gets one in the same printf as the line, so the line
# stands on its own and no kill leaves the newline alone. The printf is the program, not the
# builtin: bash's builtin flushes at each newline, so the newline would take a write of its own.
# A last line with no newline that holds more than "- " and is a prefix of this run's line is what
# an append that a kill cut leaves, and this run completes it in place, so no part of an earlier
# attempt's line stands beside this one (panel finding C31).
last=$(tail -c 1 "$dashboard")
line="- $change $marker"
cut=
if [ -n "$last" ]; then
    unended=$(awk 'END { print }' "$dashboard")
    case $unended in "- "?*)
        case $line in "$unended"*) cut=${line#"$unended"} ;; esac
        ;;
    esac
fi
if [ -n "$cut" ]; then
    env printf '%s\n' "$cut" >>"$dashboard"
elif [ -n "$last" ]; then
    env printf '\n%s\n' "$line" >>"$dashboard"
else
    printf '%s\n' "$line" >>"$dashboard"
fi
printf '# Application\n\nAppended this line to the dashboard at `%s`:\n\n> %s\n' \
    "$dashboard" "$line" >"$evidence"
