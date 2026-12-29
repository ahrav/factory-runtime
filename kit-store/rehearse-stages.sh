#!/usr/bin/env bash
# A bad release on five made hosts: rehearse-stages.sh PROGRAM. PROGRAM is a build of kit-store. Each host is a
# store with a timer of its own under this login's systemd, around a campaign whose unit starts every two seconds.
# A good release goes from stage to stage. A bad one passes its checks, fails the first host's ordinary job, and is
# taken back while the other four go on with the last good one. A freeze then holds the next release on every host,
# also where someone puts the older head back or takes it away, until it is lifted. An urgent fix then reaches every
# host at its next pass, and the log beside the key and the one in the channel name it. It stands then, and a stop with its
# number leads each host back to the release ahead of it, while `advance` names the host whose timer rests. The script starts
# the passes itself, one behind the other, so it takes about two minutes. It touches no store and no unit but its own.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
program=$(readlink -f "$1") name=kit-stages-rehearsal-$$ hosts="1 2 3 4 5"
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
base=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; "$program" fleet "$dir/channel.json" || true; }
    for n in $hosts; do s stop "$name-tick-$n.timer" "$name-$n.timer" 2>/dev/null || true; done
    rm -rf "$units/$name"-* "$units/timers.target.wants/$name"-*; s daemon-reload
    s reset-failed "$name-*" 2>/dev/null || true
    for n in $hosts; do [ ! -d "$base-$n" ] || { chmod -R u+rwX "$base-$n"; rm -rf "$base-$n"; }; done
    chmod -R u+rwX "$dir"; rm -rf "$dir"
    exit $status
}
trap 'end' EXIT

mkdir -p "$dir/channel" "$units"; key=$dir/key
printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$program" key "$key")" > "$dir/channel.json"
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
    "$program" --top "$base-$n" --host "host-$n" setup "$dir/channel.json" "$dir/join-$n.json" > /dev/null
    s start "$name-tick-$n.timer"
done
ship() { # WORD BODY [OPTION ...]: a release whose job writes WORD into its campaign's log and then runs BODY
    t=$dir/tree-$1; mkdir -p "$t/bin"; echo "$name" > "$t/mark"
    printf '#!/bin/sh\n[ "$1" != probe ] || { echo release %s; exit; }\necho %s >> "$1"\n%s\n' "$1" "$1" "$2" > "$t/bin/tool"
    chmod 755 "$t/bin/tool"; chmod -R o+rX "$t"; "$here/two-roles.sh" "$program" ship "$dir/channel.json" "$key" made v1 "$t" says rehearsal "${@:3}"
}
round() { for n in $hosts; do "$base-$n/program" pass "$base-$n"; done; }
runs() { for n in $hosts; do printf ' host-%s: %s' "$n" "$(tail -n 1 "$dir/ticks-$n")"; done; echo; }
until_advance() { # TEXT: passes and calls of the publisher until one says TEXT, with each move printed
    for _ in $(seq 60); do
        round; "$program" advance "$dir/channel.json" "$key" > "$dir/said"
        grep -v -e ' waits at ' -e ' is signed' "$dir/said" | sed 's/^/         /' || true
        if grep -qF "$1" "$dir/said"; then return; fi
        sleep 1
    done
    say "no call said '$1': $(cat "$dir/said")"; return 1
}

ship first ''; round; sleep 3; say "the first release reaches each host at once, since the channel has no head:"; runs
"$program" sign "$dir/channel.json" "$key" made > /dev/null; round
stages=(--stages 'host-1 / host-2 host-3 / *' --uses 3)
ship good '' "${stages[@]}"; until_advance 'stands'; sleep 3; say "a good release went through three stages:"; runs
ship bad 'exit 3' "${stages[@]}"; round; sleep 3; round; say "the bad release passed its checks and runs at the first host:"; runs
until_advance 'is stopped'; round; sleep 3; say "the fleet runs:"; runs
for n in $hosts; do say "host-$n: $(grep -c '^bad$' "$dir/ticks-$n" || true) jobs of the bad release, $(grep -c '^good$' "$dir/ticks-$n") of the good one"; done
"$program" fleet "$dir/channel.json" | grep -E 'made release|was stopped|runs release' | sed 's/^/         /'
[ "$(grep -l '^bad$' "$dir"/ticks-*)" = "$dir/ticks-1" ]
[ "$(for n in $hosts; do tail -n 1 "$dir/ticks-$n"; done | sort | uniq -c | tr -s ' ')" = ' 5 good' ]
ship better '' "${stages[@]}"; until_advance 'stands'; sleep 3; say "its successor takes the same road:"; runs

# The timers rest, so that no pass comes between the next release and the freeze.
for n in $hosts; do s stop "$name-$n.timer"; done
everywhere() { [ "$(for n in $hosts; do tail -n 1 "$dir/ticks-$n"; done | sort | uniq -c | tr -s ' ')" = " 5 $1" ]; }
holds() { round; sleep 3; say "$1:"; runs; everywhere better; { "$program" status "$base-5" || true; } | grep -oE 'the channel (is frozen|shows its head|has no head).*' | sed 's/^/         host-5: /' | sort -u; }
head=$dir/channel/head.json
ship next '' --urgent 'the freeze has to hold this one' --uses 3; cp "$head" "$dir/open"
"$program" freeze "$dir/channel.json" "$key" "a bad week" > /dev/null
holds "a release for every host is in the channel, and the channel is frozen"
cp "$dir/open" "$head"; holds "someone put the head from before the freeze back"
rm "$head"; holds "someone took the head away"
"$program" advance "$dir/channel.json" "$key" > /dev/null; holds "the publisher's next call laid the frozen head again"
"$program" fleet "$dir/channel.json" | grep FROZEN
"$program" lift "$dir/channel.json" "$key" > /dev/null; round; sleep 3; say "the freeze is lifted:"; runs; everywhere next
why='the last release loses rows'
ship fix '' --urgent "$why" --uses 3; round; sleep 3; say "an urgent fix reached every host at the next pass:"; runs; everywhere fix
say "its line in the log beside the key:"; grep -F "\"why\":\"$why\"" "$key.urgent.jsonl"
say "the fleet reads it from the channel:"; "$program" fleet "$dir/channel.json" | grep -F "urgent at" | grep -F "$why"
last=$(jq -r ".body | fromjson | .kits.made.staged.release.generation" "$head")
until_advance "release $last stands"; stands() { jq -r ".body | fromjson | .kits.made.stands.generation" "$head"; }
"$program" stop "$dir/channel.json" "$key" made "$last" "it loses rows too" | sed "s/^/         /"
say "the channel names release $(stands), and release $last stood"; [ "$(stands)" -lt "$last" ]
for n in 1 2 3 4; do "$base-$n/program" pass "$base-$n"; done; sleep 3
say "the hosts behind the stop, but for the one that makes no pass:"; runs
"$program" advance "$dir/channel.json" "$key" | grep -F "at their last report ahead of the stop: host-5" | sed "s/^/         /"
round; sleep 3; say "its next pass leads it back too:"; runs; ! everywhere fix
"$program" advance "$dir/channel.json" "$key" | { ! grep -F "release $last"; }
for n in $hosts; do "$base-$n/program" --top "$base-$n" remove > /dev/null; done
sleep 3; say "the stores are removed:"; runs
