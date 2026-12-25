#!/bin/sh
# The example's applier. It reads its instruction, the first word, and writes its evidence,
# Markdown, to the second word. The instruction's list items "- request: <id>",
# "- target: <directory>" and "- authority: <n>" name the request, the target and the authority
# version, and "- change: <change>" the change; an instruction with no change is an install.
#
# Beside dashboard.md the target keeps, for each request id, the highest version the applier
# admitted, in the file <id>.authority (none reads as 0). The applier takes an exclusive flock
# of dashboard.lock beside them, which the kernel releases once no process of its holder holds
# the file open, so a killed holder leaves no lock behind. Under that lock it removes the stage
# files that a stopped run left, a failed removal being no failure of the run, and compares the
# instruction's version with the stored one: a lower one ends it at status 3, with evidence of
# both versions, and leaves the dashboard and the stored version as they were. Else, for a version
# above 0, it writes the version anew in a file of its own, renames it onto <id>.authority, and
# syncs that file and its
# name in the target directory, a failed write, rename or sync failing the applier; an install
# then ends at status 0, and an application writes dashboard.md anew with the line
# "- <change> (request <id>)" unless a line that ends with "(request <id>)"
# stands there already, so applying twice changes the target once, and ends at status 0. The
# names dashboard.lock, <id>.authority and those that begin .authority-stage. or
# .dashboard-stage. in the target
# directory are the applier's own: no request, result or record's file may take one, and a file
# at one of the last two is removed by the next run.
#
# A replaced dashboard keeps its mode bits, and no access list, owner or group: where the old one
# had an access list, the new one's group bits are that list's mask, which can give the owning
# group more than the list gave it. The stored version is read from a plain file of at most 19
# bytes that holds one to eighteen digits and one line feed, as an applier writes them, byte for
# byte: the read keeps the last byte, and `cat -v` writes a NUL byte as text that is no digit.
#
# An instruction that names no request, target or version, a request id outside ASCII letters,
# digits, - and _, a version that is no whole number of at most 18 digits, a target with no
# dashboard.md or with one that is a symbolic link, or an application over a dashboard.md that
# holds a NUL byte or cannot be read ends it at status 2
# with no evidence, and a stored version that is no whole number, is not one line with its line
# feed, as one that was cut short, or stands in
# no plain file of at most 19 bytes, a link among them, a failed read of it or listing of the
# target, or a listing that names it where its path names none, ends it at status 1 with nothing
# written. It calls no model and reaches no network. A marker immediately before a
# trailing carriage return matches the "(request <id>)" suffix.
#
# A kill between the store and the rename leaves the dashboard as it was, under the stored
# version: a reader sees the dashboard whole as it was or whole with the line, and the file's
# identity changes at each application.
set -eu

instruction=$1
evidence=$2

# The values of the instruction's list items "- <name>: <value>", the first item of each name.
# The shell reads them itself in one pass, so no process starts for them; an instruction that
# does not read leaves each value empty.
# Under the C locale `read` ends a line at its newline behind an unfinished character as well.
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
dashboard=$target/dashboard.md
# The dashboard is a regular file of the target: one that is a symbolic link is refused, so
# the rename replaces no link and writes no file that a link names.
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

# Each run makes its stage files and renames or removes them under the lock, so one that stands
# here is a stopped run's. find matches the two prefixes byte for byte, whatever the options of the
# shell that runs this script do to a pattern, and names a listing that fails in the log. cd -P
# resolves the target's path as the lock's open does, where a ".." follows a symbolic link.
(cd -P -- "$target" && LC_ALL=C find . -maxdepth 1 \
    \( -name '.authority-stage.*' -o -name '.dashboard-stage.*' \) -exec rm -f -- {} +) || :

# The stored version is read by its own path where that names an entry, a link that leads nowhere
# among them. Where it names none, the target's listing, one escaped name a line whatever
# QUOTING_STYLE holds, must not name it either before the version reads 0 (the second review
# round, C1). On a target that folds case, two ids that differ by case alone share one stored
# version, and the applier lowers no stored version.
store_file=$target/$id.authority
if [ -e "$store_file" ] || [ -L "$store_file" ]; then
    # An applier stores 18 digits and a line end at most, in a plain file: no longer file, no link
    # and no other entry, a named pipe among them, is read, and none whose length stat does not
    # give as a number of at most 19.
    if [ -L "$store_file" ] || [ ! -f "$store_file" ] ||
        ! [ "$(stat -c %s -- "$store_file")" -le 19 ]; then
        echo "apply.sh: the stored version at $store_file is no plain file of at most 19 bytes" >&2
        exit 1
    fi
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
    names=$(LC_ALL=C ls -A -b -- "$target") || exit 1
    case "
$names
" in *"
$id.authority
"*)
        echo "apply.sh: the listing of $target names $id.authority, which its path does not" >&2
        exit 1
        ;;
    esac
    stored=0
fi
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
# ahead of any reading of its text. The comparison streams, and cmp alone decides it: a tr that
# fails short of the dashboard's end refuses as well, and one that fails behind its last byte
# does not.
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

# Under the lock the dashboard is replaced by one rename (the second review round, C3): its
# bytes and this run's line go through one descriptor into a file that mktemp makes for this run
# alone, which takes the dashboard's mode, and dd syncs that descriptor; the file is renamed onto
# the dashboard's name, and the name is synced. A last line with no newline gets one ahead of the
# line, whatever it holds.
last=$(tail -c 1 "$dashboard")
line="- $change $marker"
staged=$(mktemp "$target/.dashboard-stage.XXXXXXXX")
trap 'rm -f -- "$staged"' EXIT
chmod --reference="$dashboard" -- "$staged"
{
    cat -- "$dashboard"
    if [ -n "$last" ]; then printf '\n'; fi
    printf '%s\n' "$line"
    dd if=/dev/null conv=fsync status=none
} >"$staged"
mv -fT -- "$staged" "$dashboard"
trap - EXIT
sync "$target"
printf '# Application\n\nAppended this line to the dashboard at `%s`:\n\n> %s\n' \
    "$dashboard" "$line" >"$evidence"
