#!/bin/sh
# The example's applier. It reads its instruction, the first word, and appends the line
# "- <change> (request <id>)" to dashboard.md in the target directory unless a line that ends
# with "(request <id>)" stands there already, so applying twice changes the target once. It
# writes its evidence, Markdown, to the second word, and ends at status 0. An instruction that
# names no request, target or change, or a target with no dashboard.md, ends it at status 2 with
# no evidence. It calls no model and reaches no network.
#
# A marker immediately before a trailing carriage return matches the "(request <id>)" suffix.
# The rename publishes the complete dashboard in one step. A command that fails on the way, such
# as the read of the copy's last byte, ends the script at a status above 0 with the dashboard
# left as it was and no evidence written (`set -e`).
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
if [ ! -f "$dashboard" ]; then
    echo "apply.sh: no dashboard at $dashboard" >&2
    exit 2
fi

copy=$target/.dashboard.md.apply-$$
trap 'rm -f "$copy"' EXIT
trap 'exit 1' HUP INT TERM
cp -p "$dashboard" "$copy"

marker="(request $id)"
held=$(MARKER=$marker awk '
    BEGIN { n = length(ENVIRON["MARKER"]) }
    { sub(/\r$/, "") }
    length($0) >= n && substr($0, length($0) - n + 1) == ENVIRON["MARKER"] { count++ }
    END { print count + 0 }
' "$copy")

if [ "$held" -gt 0 ]; then
    printf '# Application\n\nThe dashboard at `%s` holds a line for request %s already; it is left as it was.\n' \
        "$dashboard" "$id" >"$evidence"
    exit 0
fi

# A file whose last line has no newline gets one first, so the new line stands on its own.
last=$(tail -c 1 "$copy")
if [ -n "$last" ]; then
    printf '\n' >>"$copy"
fi
line="- $change $marker"
printf '%s\n' "$line" >>"$copy"
mv -f "$copy" "$dashboard"
printf '# Application\n\nAppended this line to the dashboard at `%s`:\n\n> %s\n' \
    "$dashboard" "$line" >"$evidence"
