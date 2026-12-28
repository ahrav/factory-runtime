#!/usr/bin/env bash
# The publisher's machine is lost with its key: rehearse-loss.sh PROGRAM [NAME]. PROGRAM is a build of kit-store. Each of five made
# hosts is a store with a timer of its own under this login's systemd, around a campaign whose unit starts every two seconds.
# At the loss one release stands, a later one was stopped, and another kit is frozen with a release on trial that no host has yet. The script removes the directory with the
# key, the publisher's copy of the head and `channel.json`. It takes the channel from a host's own store, brings a new key to each
# host by on-host.sh, and ends with a first new release on all five. It prints the time between, and each command of the README that
# it takes by hand. NAME begins the name of all that it makes: drill.sh gives one of its own. It copies no key, and it touches
# no store and no unit but its own.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
program=$(readlink -f "$1") name=${2:-kit-loss-rehearsal-$$} hosts="1 2 3 4 5"
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
base=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; "$program" fleet "$channel" || true; }
    for n in $hosts; do s stop "$name-tick-$n.timer" "$name-$n.timer" 2>/dev/null || true; done
    s stop "$name-*" 2>/dev/null || true
    rm -rf "$units/$name"-* "$units/timers.target.wants/$name"-*; s daemon-reload
    s reset-failed "$name-*" 2>/dev/null || true
    for n in $hosts; do [ ! -d "$base-$n" ] || { chmod -R u+rwX "$base-$n"; rm -rf "$base-$n"; }; done
    chmod -R u+rwX "$dir"; rm -rf "$dir"
    exit $status
}
trap 'end' EXIT


mkdir -p "$dir/channel" "$units" "$dir/machine"; channel=$dir/machine/channel.json
printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$program" key "$dir/machine/first")" > "$channel"
printf '#!/bin/sh\n"$TREE/bin/tool" probe | grep -q "^release "\n' > "$dir/says"
for n in $hosts; do
    printf '#!/bin/sh\necho own >> %s\n' "$dir/ticks-$n" > "$dir/own-$n"; chmod 755 "$dir/own-$n"
    printf '[Service]\nType=oneshot\nExecStart=%s %s\n' "$dir/own-$n" "$dir/ticks-$n" > "$units/$name-tick-$n.service"
    printf '[Timer]\nOnActiveSec=1\nOnUnitInactiveSec=2\nAccuracySec=100ms\n' > "$units/$name-tick-$n.timer"
    printf '{"campaign":"camp-%s","kit":"made","contract":"v1","checks":{"says":"says"},"units":{"%s.service":"bin/tool"}}' \
        "$n" "$name-tick-$n" > "$dir/join-$n.json"
done
s daemon-reload
printf '{"campaign":"camp-1","kit":"side","contract":"v1","checks":{"says":"says"}}' > "$dir/join-side.json"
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
    chmod 755 "$t/bin/tool"; chmod -R o+rX "$t"; "$program" ship "$channel" "$dir/$1" "${kit:-made}" v1 "$t" says rehearsal "${@:3}"
}
round() { for n in "$@"; do "$base-$n/program" pass "$base-$n"; done; }
runs() { # WHAT and a word for each host: prints what each host runs, and ends the script where one runs another
    sleep 3; say "$1:"
    for n in $hosts; do
        shift
        # A busy host starts a job of the timer late.
        for _ in $(seq 40); do now=$(tail -n 1 "$dir/ticks-$n" 2> /dev/null || true); [ "$now" != "$1" ] || break; sleep 0.5; done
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
quote() { sed "s|$dir/||g; s/^/         /" | cut -c 1-150; }
by_hand() { # COMMAND [HOST]: runs a command of README.md with this rehearsal's program, paths and host
    local word words=()
    say "by hand: ${1/HOST/${2:-}}" >&2
    for word in $1; do
        case $word in
        kit-store) word=$program ;;
        kit-store/on-host.sh) word=$here/on-host.sh ;;
        "~/.local/share/systemd/kit-store/config.json") word=$base-1/config.json ;;
        CHANNEL.json) word=$dir/new/channel.json ;;
        OLD.json) word=$dir/new/old.json ;;
        NEW-KEY) word=$dir/new/key ;;
        HOST) word=$2 ;;
        esac
        words+=("$word")
    done
    "${words[@]}"
}
force() { jq -S '.body | fromjson | {frozen, kits}' "$dir/channel/head.json"; }

ship machine/first one; kit=side ship machine/first side; "$program" sign "$channel" "$dir/machine/first" made side > /dev/null
"$base-1/program" --top "$base-1" join "$dir/join-side.json" > /dev/null
round $hosts; runs "a release runs on each host" one one one one one
why "camp-1 side: runs release 1" 1
ship machine/first two --urgent "the first one was slow" --uses 1; round $hosts
for _ in $(seq 20); do sleep 2; round $hosts; "$program" advance "$channel" "$dir/machine/first" > "$dir/said"; ! grep -qF stands "$dir/said" || break; done
round $hosts; runs "an urgent release stands" two two two two two
ship machine/first bad --stages 'host-1 / *' --uses 1; round 1
"$program" stop "$channel" "$dir/machine/first" made 3 "it loses rows" > /dev/null
kit=side ship machine/first late --stages host-1
"$program" freeze "$channel" "$dir/machine/first" "a bad week" side > /dev/null
round $hosts; runs "release 3 is stopped, and the kit side is frozen" two two two two two
force > "$dir/before"

rm -rf "$dir/machine"; start=$(date +%s); say "the machine is lost, with the key, the copy of the head and channel.json"
mkdir "$dir/new"; channel=$dir/new/channel.json
by_hand 'jq .channel ~/.local/share/systemd/kit-store/config.json' > "$channel"
cp "$channel" "$dir/new/old.json"
new=$(by_hand 'kit-store key NEW-KEY')
by_hand 'kit-store rotate CHANNEL.json NEW-KEY --lost' | quote
force > "$dir/after"; cmp "$dir/before" "$dir/after"; say "the head has each release, stop and freeze that it had"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/ssh"; chmod 755 "$dir/ssh"
mkdir "$dir/programs"; cp "$program" "$dir/programs/kit-store-$(uname -m)"
for n in $hosts; do
    KIT_STORE_SSH=$dir/ssh KIT_STORE_PROGRAMS=$dir/programs KIT_STORE_TOP=$base-$n \
        by_hand 'kit-store/on-host.sh HOST setup CHANNEL.json' "host-$n" > /dev/null
    grep -qF "$new" "$base-$n/config.json"
done
rest; round $hosts; [ "$(by_hand 'kit-store fleet CHANNEL.json' | grep -cF ', on the present key')" = 5 ]
say "setup has brought the new key to each host, $(($(date +%s) - start)) s behind the loss"
runs "the stopped release stays away" two two two two two
why "the channel is frozen since" $hosts
why "camp-1 side: runs release 1" 1; if grep -F "camp-1 side: runs release 2" "$dir/said"; then say "the frozen kit moved on"; exit 1; fi
if "$program" ship "$channel" "$dir/new/key" side v1 "$dir/tree-one" says > "$dir/said" 2>&1; then say "the frozen kit took a release"; exit 1; fi
grep -o 'frozen since.*' "$dir/said" | head -n 1 | quote
if "$program" stop "$channel" "$dir/new/key" made 3 again > "$dir/said" 2>&1; then say "release 3 was on trial again"; exit 1; fi

ship new/key next --stages 'host-1 / host-2 host-3 / *' --uses 1
for _ in $(seq 60); do
    round $hosts; sleep 2; round $hosts; "$program" advance "$channel" "$dir/new/key" > "$dir/said"
    ! grep -qF 'stands' "$dir/said" || break
done
round $hosts; runs "the first release by the new key went through its stages" next next next next next
grep -qF 'stands' "$dir/said"; say "the first new release stands on five hosts, $(($(date +%s) - start)) s behind the loss"
say "the old channel.json still reads the log of urgent releases:"
{ by_hand 'kit-store fleet OLD.json' 2>&1 || true; } | grep -F "urgent at" | grep -F "the first one was slow" | quote
for n in $hosts; do "$base-$n/program" --top "$base-$n" remove > /dev/null; done
runs "the stores are removed" own own own own own
