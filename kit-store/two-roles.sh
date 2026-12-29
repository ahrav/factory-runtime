#!/bin/sh
# two-roles.sh PROGRAM ARG ...: a call of the publisher on a made channel, for the tests and the rehearsals. Where the call takes the check by
# two roles, two made sessions pass its text here and the call is made again. Each channel of the call has to be a made one.
program=$1; shift
said=$(mktemp -d "${TMPDIR:-/tmp}/two-roles.XXXXXX") || exit 1
PI_SESSION_ID=${PI_SESSION_ID:-the author}; export PI_SESSION_ID
"$program" "$@" >"$said/text" 2>"$said/err"
status=$?
if ! grep -q 'This call takes the check by two roles' "$said/err"; then
    cat "$said/text"; cat "$said/err" >&2; rm -r "$said"; exit $status
fi
# A made channel is a directory below TMPDIR, or a bucket behind an `aws` that lies there. Its file alone says nothing, since a copy of a real
# one can lie there too.
base=$(readlink -f "${TMPDIR:-/tmp}")
made() {
    source=$(tr -d '\n' <"$1" | grep -o '"source"[[:space:]]*:[[:space:]]*"[^"\\]*"') || return 1
    source=${source%\"}; source=${source##*\"}
    case $source in
    s3://*) place=$(command -v aws) && place=$(readlink -f "$place") || return 1 ;;
    *) place=$(readlink -f "$source") && [ -d "$place" ] || return 1 ;;
    esac
    case $place in "$base"/*) ;; *) return 1 ;; esac
}
printf '%s\n' "$2" | tr ',' '\n' >"$said/files"
while IFS= read -r file; do
    made "$file" || { echo "two-roles.sh: $file is no made channel below $base, so two sessions have to look" >&2; rm -r "$said"; exit 2; }
done <"$said/files"
for role in proof break; do
    echo "$role: the made cases ran" >"$said/ran"
    PI_SESSION_ID="the made one of $role" "$program" looked "$said/text" $role passed "$said/ran" >"$said/$role" || exit 1
done
# A signal to this process has to reach the program, so the results go in as open files and the directory is gone by then.
exec 3<"$said/proof" 4<"$said/break"
rm -r "$said"
exec "$program" "$@" --looked /dev/fd/3 --looked /dev/fd/4
