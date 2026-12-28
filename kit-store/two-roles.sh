#!/bin/sh
# two-roles.sh PROGRAM ARG ...: a call of the publisher on a made channel, for the tests and the rehearsals. Where the call takes the check by
# two roles, two made sessions pass its text here and the call is made again. The channel's file has to lie below TMPDIR.
program=$1; shift
said=$(mktemp -d "${TMPDIR:-/tmp}/two-roles.XXXXXX") || exit 1
PI_SESSION_ID=${PI_SESSION_ID:-the author}; export PI_SESSION_ID
"$program" "$@" >"$said/text" 2>"$said/err"
status=$?
if ! grep -q 'This call takes the check by two roles' "$said/err"; then
    cat "$said/text"; cat "$said/err" >&2; rm -r "$said"; exit $status
fi
case $(readlink -f "${2%%,*}") in
"$(readlink -f "${TMPDIR:-/tmp}")"/*) ;;
*) echo "two-roles.sh: $2 is no made channel below ${TMPDIR:-/tmp}, so two sessions have to look" >&2; exit 2 ;;
esac
for role in proof break; do
    echo "$role: the made cases ran" >"$said/ran"
    PI_SESSION_ID="the made one of $role" "$program" looked "$said/text" $role passed "$said/ran" >"$said/$role" || exit 1
done
# A signal to this process has to reach the program, so the results go in as open files and the directory is gone by then.
exec 3<"$said/proof" 4<"$said/break"
rm -r "$said"
exec "$program" "$@" --looked /dev/fd/3 --looked /dev/fd/4
