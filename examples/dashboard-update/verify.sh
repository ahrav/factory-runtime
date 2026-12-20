#!/bin/sh
# The example's verifier. It reads dashboard.md in the target directory itself and takes nothing
# from the applier. It passes where exactly one line ends with "(request <id>)" and that line
# holds the change, and quotes that line in its evidence, Markdown, written to the second word;
# otherwise it ends at status 1. It calls no model and reaches no network.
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
    echo "verify.sh: the instruction names no request, target or change" >&2
    exit 2
fi
dashboard=$target/dashboard.md
if [ ! -f "$dashboard" ]; then
    printf '# Verification\n\nFailed: no dashboard at `%s`.\n' "$dashboard" >"$evidence"
    exit 1
fi

marker="(request $id)"
lines=$(MARKER=$marker awk '
    { n = length(ENVIRON["MARKER"]) }
    length($0) >= n && substr($0, length($0) - n + 1) == ENVIRON["MARKER"]
' "$dashboard")
count=$(printf '%s' "$lines" | awk 'END { print NR }')

if [ "$count" -ne 1 ]; then
    printf '# Verification\n\nFailed: %s lines of the dashboard at `%s` end with `%s`, where one is expected.\n' \
        "$count" "$dashboard" "$marker" >"$evidence"
    exit 1
fi
case $lines in
*"$change"*) ;;
*)
    printf '# Verification\n\nFailed: the line for request %s does not hold the change:\n\n> %s\n' \
        "$id" "$lines" >"$evidence"
    exit 1
    ;;
esac
printf '# Verification\n\nPassed: one line of the dashboard at `%s` ends with `%s` and holds the change:\n\n> %s\n' \
    "$dashboard" "$marker" "$lines" >"$evidence"
