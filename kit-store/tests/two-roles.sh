#!/bin/sh
# Makes a call of the publisher on a made channel, for the tests and the rehearsals: two-roles.sh PROGRAM ARG ... Where the call takes the
# two-role check, this script gives both results from two sessions of its own and makes the call again. No real channel has a use for it.
program=$1; shift
said=$(mktemp -d "${TMPDIR:-/tmp}/two-roles.XXXXXX") || exit 1
PI_SESSION_ID=${PI_SESSION_ID:-the author}; export PI_SESSION_ID
"$program" "$@" >"$said/out" 2>"$said/err"
status=$?
act=$(sed -n 's/.*takes the two-role check \([0-9a-f]*\)\. .*/\1/p' "$said/err")
key=$(sed -n 's/.*`kit-store looked \([^`]*\)` prints.*/\1/p' "$said/err")
if [ -z "$act" ]; then
    cat "$said/out"; cat "$said/err" >&2; rm -r "$said"; exit $status
fi
for role in proof break; do
    echo "$role: the made cases ran" >"$said/$role"
    PI_SESSION_ID="the made one of $role" "$program" looked "$key" "$act" $role passed "$said/$role" >/dev/null || exit 1
done
rm -r "$said"
exec "$program" "$@"
