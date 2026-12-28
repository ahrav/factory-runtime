#!/usr/bin/env bash
# A new key for the publisher on five made hosts: rehearse-rotation.sh PROGRAM [NAME]. PROGRAM is a build of kit-store, and NAME
# begins the name of all that the script makes: drill.sh gives one of its own. Each
# host is a store with a timer of its own under this login's systemd, around a campaign whose unit starts every two
# seconds. The key changes through the channel while the fifth host is away. The other four then take a release by the
# new key and refuse a release and a head by the old one. The fifth returns and follows. Then the new key is stolen too:
# its thief leads one host to a key of his own, and `setup` over on-host.sh brings a third key to every host. The script
# starts the passes itself, one behind the other, so it takes about a minute. It touches no store and no unit but its own.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
program=$(readlink -f "$1") name=${2:-kit-rotation-rehearsal-$$} hosts="1 2 3 4 5"
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
base=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; "$program" fleet "$dir/channel.json" || true; }
    for n in $hosts; do s stop "$name-tick-$n.timer" "$name-$n.timer" 2>/dev/null || true; done
    s stop "$name-*" 2>/dev/null || true
    rm -rf "$units/$name"-* "$units/timers.target.wants/$name"-*; s daemon-reload
    s reset-failed "$name-*" 2>/dev/null || true
    for n in $hosts; do [ ! -d "$base-$n" ] || { chmod -R u+rwX "$base-$n"; rm -rf "$base-$n"; }; done
    chmod -R u+rwX "$dir"; rm -rf "$dir"
    exit $status
}
trap 'end' EXIT

mkdir -p "$dir/channel" "$units"; channel=$dir/channel.json
printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$program" key "$dir/first")" > "$channel"
printf '#!/bin/sh\n"$TREE/bin/tool" probe | grep -q "^release "\n' > "$dir/says"
for n in $hosts; do
    printf '#!/bin/sh\necho own >> %s\n' "$dir/ticks-$n" > "$dir/own-$n"; chmod 755 "$dir/own-$n"
    printf '[Service]\nType=oneshot\nExecStart=%s %s\n' "$dir/own-$n" "$dir/ticks-$n" > "$units/$name-tick-$n.service"
    printf '[Timer]\nOnActiveSec=1\nOnUnitInactiveSec=2\nAccuracySec=100ms\n' > "$units/$name-tick-$n.timer"
    printf '{"campaign":"camp-%s","kit":"made","contract":"v1","checks":{"says":"says"},"units":{"%s.service":"bin/tool"}}' \
        "$n" "$name-tick-$n" > "$dir/join-$n.json"
done
s daemon-reload
for n in $hosts; do
    "$program" --top "$base-$n" --host "host-$n" setup "$channel" "$dir/join-$n.json" > /dev/null
    s start "$name-tick-$n.timer"
done
# The script starts each pass from here, so that none comes between an act of the thief and its undoing.
rest() { for n in $hosts; do s stop "$name-$n.timer"; done; }
rest
ship() { # KEY WORD: a release for every host, whose job writes WORD into its campaign's log
    t=$dir/tree-$2; mkdir -p "$t/bin"; echo "$name" > "$t/mark"
    printf '#!/bin/sh\n[ "$1" != probe ] || { echo release %s; exit; }\necho %s >> "$1"\n' "$2" "$2" > "$t/bin/tool"
    chmod 755 "$t/bin/tool"; chmod -R o+rX "$t"; "$program" ship "$channel" "$dir/$1" made v1 "$t" says rehearsal "${@:3}"
}
round() { for n in "$@"; do "$base-$n/program" pass "$base-$n"; done; }
runs() { # WHAT and a word for each host: prints what each host runs, and ends the script where one runs another
    sleep 3; say "$1:"
    for n in $hosts; do
        shift
        # A busy host starts a job of the timer late.
        for _ in $(seq 40); do now=$(tail -n 1 "$dir/ticks-$n"); [ "$now" != "$1" ] || break; sleep 0.5; done
        printf ' host-%s: %s' "$n" "$now"
        [ "$now" = "$1" ] || { printf '\nhost-%s has to run %s\n' "$n" "$1"; return 1; }
    done; echo
}
why() { # TEXT N ...: each host N says TEXT
    for n in "${@:2}"; do
        { "$program" status "$base-$n" || true; } > "$dir/said"
        grep -oF -m 1 "$1" "$dir/said" | sed "s/^/         host-$n: /" || { cat "$dir/said"; return 1; }
    done
}
on() { # KEY N ...: each host N has the key KEY in its store
    for n in "${@:2}"; do grep -qF "$1" "$base-$n/config.json" || { say "host-$n is on another key"; return 1; }; done
}
quote() { sed "s|$dir/||g; s/^/         /" | cut -c 1-150; }
# What the thief of the key KEY signs for the channel as it stands: two releases, which take the numbers of the
# publisher's next two, and a head above each one that a host has seen. It lies in his-KEY until `refused` lays it out.
steal() { # KEY
    cp -a "$dir/channel" "$dir/kept"; cp "$dir/$1" "$dir/stolen-$1"
    for n in 1 2; do ship "stolen-$1" "poison-$1-$n" --urgent rehearsal > /dev/null; done
    for n in $(seq 9); do "$program" sign "$channel" "$dir/stolen-$1" > /dev/null; done
    mv "$dir/channel" "$dir/his-$1"; mv "$dir/kept" "$dir/channel"
}
refused() { # KEY RELEASE HOSTS and a word for each host: HOSTS refuse what the thief of KEY signed
    his=$dir/his-$1 number=$2 at=$3; shift 3
    cp -a "$dir/channel" "$dir/kept"
    cp "$his/made/releases/$number.json" "$dir/channel/made/releases/$number.json"; round $at
    runs "a release signed by the lost key is in the channel" "$@"
    why "made: releases/$number is not signed by the publisher" $at
    cp -a "$his/." "$dir/channel/"; round $at
    runs "a head signed by the lost key is there too" "$@"
    why "the channel's head is not signed by the publisher" $at
    rm -rf "$dir/channel"; mv "$dir/kept" "$dir/channel"
}

ship first one; "$program" sign "$channel" "$dir/first" made > /dev/null; round $hosts
runs "a release by the first key runs on each host" one one one one one
steal first

s stop "$name-tick-5.timer"; say "host-5 is away, and the key changes through the channel"
second=$("$program" key "$dir/second")
"$program" rotate "$channel" "$dir/first" "$dir/second" | quote
round 1 2 3 4; on "$second" 1 2 3 4
"$program" fleet "$channel" | grep -F 'PRESENT KEY' | quote
ship second two --urgent rehearsal; round 1 2 3 4
runs "four hosts take a release by the second key" two two two two one
ship second three --urgent rehearsal
refused first 3 "1 2 3 4" two two two two one
s start "$name-tick-5.timer"; round $hosts; on "$second" $hosts
runs "host-5 is back and followed the key" three three three three three

say "the second key is stolen, and its thief leads host-1 to a key of his own"
steal second
cp "$channel" "$dir/kept.json"; cp -a "$dir/channel" "$dir/kept"
own=$("$program" key "$dir/own"); "$program" rotate "$channel" "$dir/second" "$dir/own" > /dev/null
round 1; on "$own" 1
mv "$dir/channel/keys/$second.json" "$dir/kept/keys/"; rm -rf "$dir/channel"; mv "$dir/kept" "$dir/channel"
mv "$dir/kept.json" "$channel"
third=$("$program" key "$dir/third")
"$program" rotate "$channel" "$dir/second" "$dir/third" --stolen | quote
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/ssh"; chmod 755 "$dir/ssh"
mkdir "$dir/programs"; cp "$program" "$dir/programs/kit-store-$(uname -m)"
for n in $hosts; do
    KIT_STORE_SSH=$dir/ssh KIT_STORE_PROGRAMS=$dir/programs KIT_STORE_TOP=$base-$n \
        "$here/on-host.sh" "host-$n" setup "$channel" > /dev/null
done
rest; round $hosts; on "$third" $hosts; [ -f "$dir/channel/keys/$second.json" ]
runs "setup named no join, and no host follows the thief's object" three three three three three
ship third four --urgent rehearsal; round $hosts
runs "each host takes a release by the third key" four four four four four
ship third five --urgent rehearsal
refused second 5 "$hosts" four four four four four
round $hosts; on "$third" $hosts; runs "the publisher's channel again" five five five five five
"$program" fleet "$channel" | grep -F ', on the present key' | quote
[ "$("$program" fleet "$channel" | grep -cF ', on the present key')" = 5 ]
if grep -l poison "$dir"/ticks-*; then say "a job of the thief ran"; exit 1; fi
for n in $hosts; do "$base-$n/program" --top "$base-$n" remove > /dev/null; done
runs "the stores are removed" own own own own own
