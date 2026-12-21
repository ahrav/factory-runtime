#!/bin/sh
# The example's applier. It reads its instruction, the first word, and appends the line
# "- <change> (request <id>)" to dashboard.md in the target directory unless a line that ends
# with "(request <id>)" stands there already, so applying twice changes the target once. It
# writes its evidence, Markdown, to the second word, and ends at status 0. An instruction that
# names no request, target or change, a target with no dashboard.md, or a dashboard.md that
# holds a NUL byte ends it at status 2 with no evidence. It calls no model and reaches no
# network. A marker immediately before a trailing carriage return matches the
# "(request <id>)" suffix.
#
# An append removes no line that another writer added. Two applications of one request that
# run at once can each append their line, since the check and the append are two steps (the
# next milestone puts them under one lock). A kill between the check and the append leaves the
# dashboard as it was.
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
if [ -z "$id" ] || [ -z "$target" ] || [ -z "$change" ]; then
    echo "apply.sh: the instruction names no request, target or change" >&2
    exit 2
fi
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

# A file whose last line has no newline gets one in the same write as the line, so the line
# stands on its own and no kill of the applier with its children leaves the newline alone. The
# line reaches dd as data on its input and not as a program's argument, which Linux holds to 32
# pages; dd gathers its whole input, the newline, the line and its newline, into one block of
# 256 KiB, larger than the largest line the request's bound admits, and appends it in one write.
last=$(tail -c 1 "$dashboard")
line="- $change $marker"
if [ -n "$last" ]; then
    printf '\n%s\n' "$line" | dd of="$dashboard" bs=256K iflag=fullblock oflag=append \
        conv=notrunc status=none
else
    printf '%s\n' "$line" >>"$dashboard"
fi
printf '# Application\n\nAppended this line to the dashboard at `%s`:\n\n> %s\n' \
    "$dashboard" "$line" >"$evidence"
