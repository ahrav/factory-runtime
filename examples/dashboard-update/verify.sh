#!/bin/sh
# The example's verifier. It reads dashboard.md in the target directory itself and takes nothing
# from the applier. It passes where exactly one line ends with "(request <id>)" and that line is
# "- <change> (request <id>)", and quotes that line in its evidence, Markdown, written to the
# second word. Otherwise, a dashboard.md that holds a NUL byte or that it may not read among
# them, it writes what it read and ends at status 1; an instruction that names no request, target
# or change ends it at status 2 with no evidence. A command that fails on the way ends it at a
# status above 0, with
# no evidence or a short one (`set -e`). It calls no model and reaches no network.
#
# It reads the dashboard once, into a copy of its own, behind a sync of the dashboard's content
# and one of the target directory, which holds its name, by the `sync FILE` of GNU coreutils, so
# that the bytes and the name that those syncs covered are durable under the model the README
# states, also where an applier was cut between its rename and its own sync of the name; a write
# or a rename that lands between a sync and the read is read and not covered. Where either sync
# fails it ends above status 0 with no evidence. The copy stands
# in the worker's temporary directory, TMPDIR or else /tmp, readable by the worker's user alone,
# until the verifier ends; one killed at its limit leaves it there. Every evidence
# written behind that read ends with the list item "- revision: <SHA-256 of the bytes read>",
# followed by "- found: present" where it passes and "- found: absent" where no line ends with
# "(request <id>)"; it states no finding for any other reading.
#
# A marker immediately before a trailing carriage return matches the "(request <id>)" suffix.
#
# From GNU coreutils 8.24, `sync FILE` syncs the named file and exits with a nonzero status if
# that sync fails. An older `sync` ignores its operand: a run of a distribution's build of 8.22 on
# Linux arm64 printed "ignoring all arguments", called sync(2), a sync of every file system, and
# no fsync(2), and ended at status 0 for an operand that does not exist as well, so it reports no
# failure of the dashboard's sync.
set -eu

instruction=$1
evidence=$2

# The values of the instruction's list items "- <name>: <value>", the first item of each name.
# The shell reads them itself in one pass, so no process starts for them; an instruction that
# does not read leaves each value empty.
# Under the C locale `read` ends a line at its newline behind an unfinished character as well.
unset id target change
while LC_ALL=C IFS= read -r item || [ -n "$item" ]; do
    case $item in
    '- request: '*) [ -n "${id+set}" ] || id=${item#'- request: '} ;;
    '- target: '*) [ -n "${target+set}" ] || target=${item#'- target: '} ;;
    '- change: '*) [ -n "${change+set}" ] || change=${item#'- change: '} ;;
    esac
done <"$instruction" || true
id=${id-} target=${target-} change=${change-}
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
if [ ! -r "$dashboard" ]; then
    printf '# Verification\n\nFailed: the dashboard at `%s` cannot be read.\n' "$dashboard" >"$evidence"
    exit 1
fi
# Ahead of the copy's making, so a verifier that is killed in a sync leaves no file behind.
sync -- "$dashboard" "$target"
copy=$(mktemp)
# A relative TMPDIR gives a relative name, which awk, cmp or rm could read as an option or an
# assignment.
case $copy in /*) ;; *) copy=$PWD/$copy ;; esac
trap 'rm -f "$copy"' EXIT
cat "$dashboard" >"$copy"
revision=$(sha256sum <"$copy")
revision=${revision%% *}

# Ends the evidence with the revision and, where $2 names one, the finding, and ends the
# verifier at status $1.
end() {
    printf '\n- revision: %s\n' "$revision" >>"$evidence"
    [ -z "$2" ] || printf -- '- found: %s\n' "$2" >>"$evidence"
    exit "$1"
}

# The shell drops a NUL byte from a command's output, so a dashboard that holds one fails ahead
# of any reading of its text. The comparison streams, and cmp alone decides it: a tr that fails
# short of the copy's end fails it as well, and one that fails behind its last byte does not.
# shellcheck disable=SC2094 # tr and cmp both only read the copy.
if ! tr -d '\000' <"$copy" | cmp -s - "$copy"; then
    printf '# Verification\n\nFailed: the dashboard at `%s` holds a NUL byte, or could not be read.\n' \
        "$dashboard" >"$evidence"
    end 1 ''
fi

marker="(request $id)"
lines=$(MARKER=$marker awk '
    BEGIN { n = length(ENVIRON["MARKER"]) }
    { sub(/\r$/, "") }
    length($0) >= n && substr($0, length($0) - n + 1) == ENVIRON["MARKER"]
' <"$copy")
count=$(printf '%s' "$lines" | awk 'END { print NR }')

if [ "$count" -ne 1 ]; then
    printf '# Verification\n\nFailed: %s lines of the dashboard at `%s` end with `%s`, where one is expected.\n' \
        "$count" "$dashboard" "$marker" >"$evidence"
    [ "$count" -ne 0 ] || end 1 absent
    end 1 ''
fi
expected="- $change $marker"
if [ "$lines" != "$expected" ]; then
    {
        printf '# Verification\n\nFailed: the line for request %s is not the line of the change.\n' "$id"
        printf '\nRead:\n\n> %s\n\nExpected:\n\n> %s\n' "$lines" "$expected"
    } >"$evidence"
    end 1 ''
fi
printf '# Verification\n\nPassed: one line of the dashboard at `%s` ends with `%s` and holds the change:\n\n> %s\n' \
    "$dashboard" "$marker" "$lines" >"$evidence"
end 0 present
