#!/bin/sh
# The example's verifier. It reads dashboard.md in the target directory itself and takes nothing
# from the applier. It passes where exactly one line ends with "(request <id>)" and that line is
# "- <change> (request <id>)", and quotes that line in its evidence, Markdown, written to the
# second word. Otherwise, a dashboard.md that holds a NUL byte among them, it writes what it
# read and ends at status 1; an instruction that names no request, target or change ends it at
# status 2 with no evidence. A command that fails on the way ends it at a status above 0, with
# no evidence or a short one (`set -e`). It calls no model and reaches no network.
#
# It reads the dashboard once, into a copy of its own, and every evidence written behind that
# read ends with the list item "- revision: <SHA-256 of the bytes read>". It adds
# "- found: present" where it passes and "- found: absent" where no line ends with
# "(request <id>)", and no finding for any other reading.
#
# A marker immediately before a trailing carriage return matches the "(request <id>)" suffix.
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
# The dashboard is a regular file of the target: one that is a symbolic link fails.
if [ -L "$dashboard" ]; then
    printf '# Verification\n\nFailed: the dashboard at `%s` is a symbolic link.\n' "$dashboard" >"$evidence"
    exit 1
fi
if [ ! -f "$dashboard" ]; then
    printf '# Verification\n\nFailed: no dashboard at `%s`.\n' "$dashboard" >"$evidence"
    exit 1
fi
read=$(mktemp)
trap 'rm -f "$read"' EXIT
cat "$dashboard" >"$read"
revision=$(sha256sum <"$read")
revision=${revision%% *}

# The list items that end the evidence: the revision, then the finding $1 where there is one.
items() {
    printf '\n- revision: %s\n' "$revision"
    [ -z "$1" ] || printf -- '- found: %s\n' "$1"
}

# The shell drops a NUL byte from a command's output, so a dashboard that holds one fails ahead
# of any reading of its text. The comparison streams, and a failed tr or cmp fails as well.
# shellcheck disable=SC2094 # tr and cmp both only read the copy.
if ! tr -d '\000' <"$read" | cmp -s - "$read"; then
    {
        printf '# Verification\n\nFailed: the dashboard at `%s` holds a NUL byte, or could not be read.\n' \
            "$dashboard"
        items ''
    } >"$evidence"
    exit 1
fi

marker="(request $id)"
lines=$(MARKER=$marker awk '
    BEGIN { n = length(ENVIRON["MARKER"]) }
    { sub(/\r$/, "") }
    length($0) >= n && substr($0, length($0) - n + 1) == ENVIRON["MARKER"]
' "$read")
count=$(printf '%s' "$lines" | awk 'END { print NR }')

if [ "$count" -ne 1 ]; then
    found=
    [ "$count" -ne 0 ] || found=absent
    {
        printf '# Verification\n\nFailed: %s lines of the dashboard at `%s` end with `%s`, where one is expected.\n' \
            "$count" "$dashboard" "$marker"
        items "$found"
    } >"$evidence"
    exit 1
fi
expected="- $change $marker"
if [ "$lines" != "$expected" ]; then
    {
        printf '# Verification\n\nFailed: the line for request %s is not the line of the change.\n' "$id"
        printf '\nRead:\n\n> %s\n\nExpected:\n\n> %s\n' "$lines" "$expected"
        items ''
    } >"$evidence"
    exit 1
fi
{
    printf '# Verification\n\nPassed: one line of the dashboard at `%s` ends with `%s` and holds the change:\n\n> %s\n' \
        "$dashboard" "$marker" "$lines"
    items present
} >"$evidence"
