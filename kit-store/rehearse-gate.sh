#!/usr/bin/env bash
# Two releases with no hand: rehearse-gate.sh PROGRAM. PROGRAM is a build of kit-store. Each of five made hosts is a store with
# its own timer under this login's systemd. Two more timers are the publisher: one runs `gate` and one runs `advance`. The script
# hands a tree in, kills the first pass of the gate, and then only reads until the release stands. It then approves a second tree
# in the file of expected campaigns and reads until that one stands too. The publisher's own check looks at each tree and refuses
# one more, which has a forbidden file. The script turns the gate off and on again at the end. All of it
# takes about half an hour, since a host counts one use in each minute. It touches no store and no unit but its own.
set -euo pipefail
program=$(readlink -f "$1") name=kit-gate-rehearsal-$$ hosts="1 2 3 4 5"
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
base=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; cat "$dir"/inbox/*/outcome.json || true; "$program" fleet "$channel" || true; }
    for n in $hosts; do s stop "$name-tick-$n.timer" "$name-$n.timer" 2>/dev/null || true; done
    s stop "$name-gate.timer" "$name-advance.timer" 2>/dev/null || true
    rm -rf "$units/$name"-* "$units/timers.target.wants/$name"-*; s daemon-reload
    s reset-failed "$name-*" 2>/dev/null || true
    for n in $hosts; do [ ! -d "$base-$n" ] || { chmod -R u+rwX "$base-$n"; rm -rf "$base-$n"; }; done
    chmod -R u+rwX "$dir"; rm -rf "$dir"
    exit $status
}
trap 'end' EXIT

mkdir -p "$dir/channel" "$dir/bin" "$units"; key=$dir/key channel=$dir/channel.json inbox=$dir/inbox expected=$dir/expected
printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$program" key "$key")" > "$channel"
printf '#!/bin/sh\n"$TREE/bin/tool" probe | grep -q "^release "\n' > "$dir/says"
for n in $hosts; do
    printf '#!/bin/sh\necho own >> %s\n' "$dir/ticks-$n" > "$dir/own-$n"; chmod 755 "$dir/own-$n"
    printf '[Service]\nType=oneshot\nExecStart=%s %s\n' "$dir/own-$n" "$dir/ticks-$n" > "$units/$name-tick-$n.service"
    printf '[Timer]\nOnActiveSec=1\nOnUnitInactiveSec=2\nAccuracySec=100ms\n' > "$units/$name-tick-$n.timer"
    printf '{"campaign":"camp-%s","kit":"made","contract":"v1","checks":{"says":"says"},"units":{"%s.service":"bin/tool"}}' \
        "$n" "$name-tick-$n" > "$dir/join-$n.json"
done
tree() { # WORD: a tree whose job writes WORD into its campaign's log
    t=$dir/tree-$1; mkdir -p "$t/bin" "$t/.kit/checks"; echo "$name" > "$t/mark"; cp "$dir/says" "$t/.kit/checks/says"
    printf '#!/bin/sh\n[ "$1" != probe ] || { echo release %s; exit; }\necho %s >> "$1"\n' "$1" "$1" > "$t/bin/tool"
    chmod 755 "$t/bin/tool" "$t/.kit/checks/says"; chmod -R o+rX "$t"; echo "$t"
}
# The gate's archives go up slowly once, so that the kill meets a pass in the middle.
printf '#!/bin/sh\n[ "$1" != --zstd ] || [ -e %s ] || { : > %s; sleep 30; }\nPATH=${PATH#*:} exec tar "$@"\n' "$dir/cut" "$dir/cut" > "$dir/bin/tar"
chmod 755 "$dir/bin/tar"; : > "$expected"
timer() { # NAME COMMAND ...: a timer of the publisher, every ten seconds
    printf '[Service]\nType=oneshot\nEnvironment=PATH=%s:%s TMPDIR=%s\nExecStart=%s\n' "$dir/bin" "$PATH" "$dir" "${*:2}" > "$units/$name-$1.service"
    printf '[Timer]\nOnActiveSec=1\nOnUnitInactiveSec=10\nAccuracySec=1s\n' > "$units/$name-$1.timer"
}
# The check notes each tree that it saw, and refuses one with the file `forbidden`.
printf '#!/bin/sh\njq -r '"'"'"\(.owed) \(.digest)"'"'"' "$1/candidate.json" >> %s\n[ ! -e "$1/tree/forbidden" ] || { echo a forbidden file; exit 1; }\n' \
    "$dir/looked" > "$dir/may-ship"; chmod 755 "$dir/may-ship"
timer gate "$program" gate "$inbox" "$channel" "$key" --expected "$expected" --check "$dir/may-ship"
timer advance "$program" advance "$channel" "$key"
s daemon-reload; "$program" sign "$channel" "$key" > /dev/null
for n in $hosts; do
    "$program" --top "$base-$n" --host "host-$n" setup "$channel" "$dir/join-$n.json" > /dev/null
    printf 'host-%s\tcamp-%s\t-\tmade\t-\t-\n' "$n" "$n" >> "$expected"
    s start "$name-tick-$n.timer"
done
s start "$name-gate.timer" "$name-advance.timer"
runs() { for n in $hosts; do printf ' host-%s: %s' "$n" "$(tail -n 1 "$dir/ticks-$n")"; done; echo; }
stands() { # RELEASE WORD: reads until RELEASE stands and each host's own job runs it
    start=$(date +%s) seen=
    for _ in $(seq 2400); do
        now=$(runs); [ "$now" = "$seen" ] || { say "$now"; seen=$now; }
        if [ "$(jq -r '.body | fromjson | .kits.made | "\(.stands.generation) \(.staged)"' "$dir/channel/head.json")" = "$1 null" ] &&
            [ "$(for n in $hosts; do tail -n 1 "$dir/ticks-$n"; done | sort | uniq -c | tr -s ' ')" = " 5 $2" ]; then
            say "release $1 stands and runs on five hosts, $(($(date +%s) - start)) s behind its hand-in"; return
        fi
        sleep 1
    done
    say "release $1 does not stand"; return 1
}

place=$("$program" hand-in "$inbox" made v1 "$(tree first)" says rehearsal --stages 'host-1 / host-2 host-3 / *' --uses 1)
say "a tree is handed in: ${place##*/}"
for _ in $(seq 600); do [ ! -e "$dir/cut" ] || break; sleep 0.1; done
s kill -s KILL "$name-gate.service"; say "the pass of the gate that ships it is killed"; [ ! -e "$place/outcome.json" ]
stands 1 first; jq -e '.outcome == "shipped"' "$place/outcome.json" > /dev/null
second=$(tree second); approved=$(date -u +%FT%H:%M:%S.999Z)
awk -F'\t' -v OFS='\t' -v tree="$("$program" digest "$second"):$second" -v at="$approved" '{ $5 = tree; $6 = at; print }' "$expected" > "$dir/next"; mv "$dir/next" "$expected"
say "the file of expected campaigns approves a second tree"
"$program" owed "$expected" "$channel" | tail -n 1; stands 2 second; "$program" owed "$expected" "$channel" | tail -n 1
[ "$(ls "$dir/channel/made/releases" | wc -l)" = 2 ]; say "the channel has two releases, one for each tree"
grep -q '^false ' "$dir/looked"; grep -q '^true ' "$dir/looked"; say "the check has seen the tree that was handed in and the approved one"

bad=$(tree bad); : > "$bad/forbidden"; chmod o+r "$bad/forbidden"; place=$("$program" hand-in "$inbox" made v1 "$bad" says rehearsal --stages 'host-1 / *' --uses 1)
for _ in $(seq 300); do [ ! -e "$place/outcome.json" ] || break; sleep 0.2; done
jq -e '.outcome == "refused" and (.why | contains("a forbidden file"))' "$place/outcome.json" > /dev/null
[ "$(ls "$dir/channel/made/releases" | wc -l)" = 2 ] && [ "$(ls "$dir/channel/made/archives" | wc -l)" = 2 ]
say "the check refuses a tree with a forbidden file, and nothing of it is in the channel"

s stop "$name-gate.timer" "$name-gate.service"
place=$("$program" hand-in "$inbox" made v1 "$(tree third)" says rehearsal --stages 'host-1 / *' --uses 1)
sleep 30; [ ! -e "$place/outcome.json" ]; [ "$(ls "$dir/channel/made/releases" | wc -l)" = 2 ]
say "the gate is off: a third tree waits in the inbox for 30 s, and no release comes"
s start "$name-gate.timer"
for _ in $(seq 300); do [ ! -e "$place/outcome.json" ] || break; sleep 0.2; done
jq -e '.outcome == "shipped" and (.releases | to_entries[0].value) == 3' "$place/outcome.json" > /dev/null
say "the gate is on again, and that tree is on trial as release 3"
for n in $hosts; do "$base-$n/program" --top "$base-$n" remove > /dev/null; done; say "the stores are removed"
