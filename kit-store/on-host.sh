#!/usr/bin/env bash
# One command from the publisher's machine for a store on another host:
#   on-host.sh HOST setup CHANNEL.json [JOIN-DIRECTORY ...]
#   on-host.sh HOST enroll JOIN-DIRECTORY
#   on-host.sh HOST remove | status | WORDS OF kit-store ...
# Setup copies the program for the host's processor and each join's directory, whose join.json names
# files beside it, and then runs `kit-store setup` there. The host needs nothing else ahead of it.
# Enroll copies the join's directory alone, and the store that stands there reads it.
# KIT_STORE_SSH holds the ssh command (default: ssh), KIT_STORE_PROGRAMS the directory with
# kit-store-aarch64 and kit-store-x86_64, and KIT_STORE_TOP another place of the store.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,11s/^# \{0,1\}//p' "$0"; exit 2; }
read -r -a ssh <<< "${KIT_STORE_SSH:-ssh}"
host=$1 word=$2
shift 2
case $host in -*) echo "on-host.sh: $host is no host" >&2; exit 2 ;; esac
top=${KIT_STORE_TOP:-}
remote() { "${ssh[@]}" "$host" bash -s; }
place='top='$(printf %q "$top")'; [ -n "$top" ] || top=$(cd ~ && pwd -P)/.local/share/systemd/kit-store'
if [ "$word" = enroll ]; then
    [ $# -eq 1 ] && [ -f "$1/join.json" ] || { echo "on-host.sh: enroll takes one directory with a join.json" >&2; exit 2; }
    {
        printf 'main() {\nset -euo pipefail; umask 077\n%s\n[ -x "$top/program" ] || { echo "no store stands at $top"; exit 1; }\n' "$place"
        printf 'dir=$(mktemp -d "${TMPDIR:-/tmp}/kit-store-enroll.XXXXXX"); trap '\''rm -rf "$dir"'\'' EXIT\nbase64 -d <<"PACK" | tar -xzf - -C "$dir"\n'
        tar -czf - -C "$1" . | base64
        printf 'PACK\n"$top/program" --top "$top" enroll "$dir/join.json"\n}\nmain\n'
    } | remote
    exit
fi
if [ "$word" != setup ]; then
    # A `remove` by a build up to 0.3.7 that a job held up took its program away. The first one of the setup ends it.
    program='program=$top/program'
    [ "$word" != remove ] || program=$program'; [ -x "$program" ] || program=$top/bin/kit-store-first'
    printf 'main() {\n%s\n%s\n[ -x "$program" ] || { echo "no store stands at $top"; exit 1; }\nexec "$program" --top "$top" %s %s\n}\nmain\n' \
        "$place" "$program" "$(printf %q "$word")" "$([ $# -eq 0 ] || printf '%q ' "$@")" | remote
    exit
fi
channel=$1
shift
programs=${KIT_STORE_PROGRAMS:?names the directory with kit-store-aarch64 and kit-store-x86_64}
arch=$(echo 'uname -m' | remote)
pack=$(mktemp -d)
trap 'rm -rf "$pack"' EXIT
cp "$programs/kit-store-$arch" "$pack/kit-store"
cp "$channel" "$pack/channel.json"
names= n=0
for join in "$@"; do
    n=$((n + 1))
    cp -r "$join" "$pack/join-$n"
    names="$names \"\$dir/join-$n/join.json\""
done
{
    # The host reads the script whole ahead of its first act, so a connection that ends early does nothing.
    printf 'main() {\nset -euo pipefail; umask 077\n%s\ndir=$(mktemp -d "${TMPDIR:-/tmp}/kit-store-setup.XXXXXX"); trap '\''rm -rf "$dir"'\'' EXIT\n' "$place"
    printf 'base64 -d <<"PACK" | tar -xzf - -C "$dir"\n'
    tar -czf - -C "$pack" . | base64
    printf 'PACK\n"$dir/kit-store" --top "$top" setup "$dir/channel.json"%s\n}\nmain\n' "$names"
} | remote
