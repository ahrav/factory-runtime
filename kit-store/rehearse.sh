#!/usr/bin/env bash
# The store on a real login of systemd, from setup to removal, around a made campaign whose unit
# starts every two seconds: rehearse.sh PROGRAM [CHANNEL.json KEY]. PROGRAM is a build of
# kit-store. The channel is a directory unless a file names another. It takes some minutes
# and touches no store and no unit but its own.
set -euo pipefail
program=$(readlink -f "$1") name=kit-store-rehearsal-$$
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
top=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
tick=$name-tick
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; "$top/program" status "$top" 2>&1 || true
        journalctl --user -u "$name*" -n 30 --no-pager -o cat || true; }
    s stop "$tick.timer" "$name.timer" 2>/dev/null || true
    s reset-failed "$tick.service" 2>/dev/null || true
    rm -rf "$units/$name".* "$units/$name"-* "$units/timers.target.wants/$name"[.-]*; s daemon-reload
    [ ! -d "$top" ] || { chmod -R u+rwX "$top"; rm -rf "$top"; }
    chmod -R u+rwX "$dir"; rm -rf "$dir"
    exit $status
}
trap 'end' EXIT

if [ $# -ge 3 ]; then cp "$2" "$dir/channel.json"; key=$(readlink -f "$3"); else
    key=$dir/key; mkdir "$dir/channel"
    printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$program" key "$key")" > "$dir/channel.json"
fi
# The campaign as it stands ahead of the store. Its unit passes a word with a space and a percent.
kit=made-$$ log=$dir/ticks
mkdir -p "$dir/join" "$units"
printf '#!/bin/sh\necho "own $1" >> %s\n' "$log" > "$dir/own"; chmod 755 "$dir/own"
printf '[Service]\nType=oneshot\nExecStart=%s "a b" 100%%%%\n' "$dir/own" > "$units/$tick.service"
printf '[Timer]\nOnActiveSec=1\nOnUnitActiveSec=2\nAccuracySec=100ms\n' > "$units/$tick.timer"
s daemon-reload; s start "$tick.timer"
command_now() { s show "$tick.service" -p ExecStart --value | sed 's/ ; start_time.*//'; }
before=$(command_now)
printf '#!/bin/sh\nout=$("$TREE/bin/tool" probe) && [ "${out#release }" != "$out" ]\n' > "$dir/join/says"
printf '{"campaign":"made","kit":"%s","contract":"v1","checks":{"says":"says"},"units":{"%s.service":"bin/tool"}}' \
    "$kit" "$tick" > "$dir/join/join.json"

ship() { # WORD BODY: a release whose tool runs BODY
    t=$dir/tree-$1; mkdir -p "$t/bin"; echo "$name" > "$t/mark"; printf '#!/bin/sh\n%s\n' "$2" > "$t/bin/tool"; chmod 755 "$t/bin/tool"
    chmod -R o+rX "$t"; "$program" ship "$dir/channel.json" "$key" "$kit" v1 "$t" says "rehearsal"
}
good() { echo "[ \"\$1\" != probe ] || { echo release $1; exit; }; echo \"release $1 \$1 \$2\" >> $log"; }
until_log() { # TEXT SECONDS: wait for a tick that says TEXT
    for _ in $(seq $(($2 * 5))); do if tail -n 1 "$log" 2>/dev/null | grep -qF "$1"; then return; fi; sleep 0.2; done
    say "no tick said '$1' in $2 s; the last: $(tail -n 1 "$log")"; return 1
}
ticks() { wc -l < "$log"; }
# Status ends above 0 while a fault stands, which is what some steps wait for.
until_status() { # TEXT SECONDS: wait for a status that says TEXT, and print that line
    for _ in $(seq "$2"); do
        "$top/program" status "$top" > "$dir/status" || true
        if grep -F "$1" "$dir/status"; then return; fi
        sleep 1
    done
    say "no status said '$1' in $2 s"; return 1
}
# Other rehearsals beside this one reload the same systemd, and a timer starts late then.
began=$(date +%s); until_log "own a b" 90 || { s status "$tick.timer" "$tick.service" --no-pager || true; ls -l "$dir"; exit 1; }
say "behind $(($(date +%s) - began)) s the campaign ticks with its own program"
first=$(ticks) start=$(date +%s)

# A unit whose later drop-in keeps its command, and a unit with two commands, are refused whole.
for bad in wins two; do
    printf '[Service]\nType=oneshot\nExecStart=%s x\n' "$dir/own" > "$units/$name-$bad.service"
    sed "s/$tick/$name-$bad/" "$dir/join/join.json" > "$dir/join/$bad.json"
done
printf 'ExecStart=%s y\n' "$dir/own" >> "$units/$name-two.service"
mkdir -p "$units/$name-wins.service.d"
printf '[Service]\nExecStart=\nExecStart=%s z\n' "$dir/own" > "$units/$name-wins.service.d/90-mine.conf"
s daemon-reload
for bad in wins two; do
    if "$program" --top "$top" --host "$name" setup "$dir/channel.json" "$dir/join/$bad.json" > "$dir/said" 2>&1; then say "$bad was taken"; exit 1; fi
    tail -n 1 "$dir/said"
done
[ "$(ls "$units/$name-wins.service.d")" = 90-mine.conf ]; [ ! -e "$units/$name-two.service.d" ]
"$program" --top "$top" --host "$name" setup "$dir/channel.json" "$dir/join/join.json"
s is-active -q "$name.timer"; say "setup: one command, and the timer runs"
laid=$(command_now)
"$program" --top "$top" --host "$name" setup "$dir/channel.json" "$dir/join/join.json" > "$dir/said"
if grep -E "by hand|another command|fault" "$dir/said"; then exit 1; fi
[ "$(command_now)" = "$laid" ]; say "the same setup again changes nothing"
at=$(date +%s); ship 1 "$(good 1)"; until_log "release 1 a b 100%" 90; say "release 1 is in use after $(($(date +%s) - at)) s"
ship broken 'echo "no such table" >&2; exit 3'
until_status "runs release 1. release 2 failed" 90; grep -q "no such table" "$dir/status"; until_log "release 1 a b" 5; say "a broken release changes no tick and says why"
# A check that takes all the memory it may have ends alone. The pass goes on and records it.
mkdir -p "$units/$name.service.d"; printf '[Service]\nMemoryMax=200M\nMemorySwapMax=0\n' > "$units/$name.service.d/limit.conf"; s daemon-reload
ship hungry 'x=0123456789abcdef; while :; do x=$x$x$x$x; done'
until_status "ended with exit status: 137" 150; until_log "release 1 a b" 5; say "a check that ran out of memory is on record"
rm -r "$units/$name.service.d"; s daemon-reload
at=$(date +%s); ship 4 "$(good 4)"; until_log "release 4 a b" 90; say "release 4 is in use after $(($(date +%s) - at)) s"

ship_self() { # WORD: this build as a release of the store. The words bad and lame add a fault: one
    # program fails each pass of this store alone, and the other starts no job
    t=$dir/self-$1; mkdir -p "$t/bin"; echo "$name" > "$t/mark"; p=$t/bin/kit-store-$(uname -m)
    case $1 in bad) fault="'pass $top'" ;; lame) fault="'run '*" ;; *) fault= ;; esac
    if [ -n "$fault" ]; then cp "$program" "$t/bin/real"
        printf '#!/bin/sh\ncase "$1 $2" in %s) echo fails in use >&2; exit 5 ;; esac\nexec "$(dirname "$(readlink -f "$0")")/real" "$@"\n' "$fault" > "$p"
    else cp "$program" "$p"; echo "$1" >> "$p"; fi
    chmod 755 "$p"; chmod -R o+rX "$t"; "$program" ship "$dir/channel.json" "$key" kit-store v1 "$t" self-test "rehearsal"
}
own() { readlink "$top/program"; }
was=$(own)
if [ $# -lt 3 ]; then
    ship_self one; for _ in $(seq 100); do [ "$(own)" = "$was" ] || break; sleep 1; done; [ "$(own)" != "$was" ]
    now=$(own); say "the store runs its own new program"
    ship_self lame; until_status "self-test: an empty store starts" 200; [ "$(own)" = "$now" ]; until_log "release 4 a b" 5; say "a program of the store that starts no job is refused ahead of its use"
    ship_self bad; until_status "failed its first pass" 200; [ "$(own)" = "$now" ]; say "a bad program of the store is taken back by its unit"
fi
# A pass that is killed hard, and the timer goes on.
s start --no-block "$name.service"; sleep 0.05; s kill -s KILL "$name.service" 2>/dev/null || true
at=$(date +%s); ship 5 "$(good 5)"; until_log "release 5 a b" 150; say "release 5 is in use after $(($(date +%s) - at)) s, behind a killed pass"

"$top/program" --top "$top" remove
[ "$(command_now)" = "$before" ]; [ ! -e "$top" ]; [ -z "$(ls "$units" | grep "^$name" | grep -v -e "$tick" -e "$name-two" -e "$name-wins" || true)" ]
until_log "own a b" 10; say "one command removes it, and the unit's command reads as before"
spent=$(($(date +%s) - start)) made=$(($(ticks) - first))
grep -vE '^(own a b|release [0-9] a b 100%)$' "$log" && { say "a tick with another text"; exit 1; }
[ $((made * 2 + spent / 10 + 4)) -ge $spent ] || { say "$made ticks in $spent s"; exit 1; }
say "every tick ran: $made in $spent s"
