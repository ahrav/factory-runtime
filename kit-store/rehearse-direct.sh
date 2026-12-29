#!/usr/bin/env bash
# A communication component on five made hosts: rehearse-direct.sh PROGRAM [EARLIER]. PROGRAM is a build of kit-store, and EARLIER an earlier one, which
# host-5 runs. One ahead of 0.3.36 reads no manifest, so its host is fenced. Each host is a store with a timer of its own under this login's systemd, around a campaign whose unit starts every two seconds. The
# script starts no pass. A direct release gets to each host by the host's own timer and runs nowhere. A publisher that is killed in its `activate`
# leaves the release in force or not, and the same call finishes it: each host takes it at its next pass. The campaign on host-4 holds, keeps what
# it runs, and takes the release behind its hold. Behind the activation no unit starts what the campaign had ahead of the store. A `stop` leads each
# host back, and each job of both releases reads what the others wrote. It takes about six minutes, and it touches no store and no unit but its own.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
program=$(readlink -f "$1") earlier=${2:+$(readlink -f "$2")} name=kit-direct-rehearsal-$$ hosts="1 2 3 4 5"
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
base=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
channel=$dir/channel.json key=$dir/key deaf=$earlier
[ -z "$earlier" ] || [ "$(printf '0.3.36\n%s\n' "$("$earlier" version)" | sort -V | head -n 1)" != 0.3.36 ] || deaf=
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; "$program" fleet "$channel" || true; tail -n 3 "$dir"/ticks-* || true; }
    for n in $hosts; do s stop "$name-tick-$n.timer" "$name-$n.timer" 2>/dev/null || true; done
    rm -rf "$units/$name"-* "$units/timers.target.wants/$name"-*; s daemon-reload
    s reset-failed "$name-*" 2>/dev/null || true
    for n in $hosts; do [ ! -d "$base-$n" ] || { chmod -R u+rwX "$base-$n"; rm -rf "$base-$n"; }; done
    chmod -R u+rwX "$dir"; rm -rf "$dir" "${words:-}"
    exit $status
}
trap 'end' EXIT

mkdir -p "$dir/channel" "$units"; chmod -R o+rX "$dir"
# A word of a campaign counts where others may read it, and the place of this script's files can be closed.
words=$(mktemp -d "/tmp/$name.XXXXXX"); mkdir "$words/camp-4"; chmod 755 "$words" "$words/camp-4"
printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$program" key "$key")" > "$channel"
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
    build=$program; [ "$n" != 5 ] || build=${earlier:-$program}
    "$build" --top "$base-$n" --host "host-$n" setup "$channel" "$dir/join-$n.json" > /dev/null
    ln -s "$words" "$base-$n/words"
done
tree() { # WORD FORMS: a release whose job adds WORD to the campaign's file, once it has read each line there as one of FORMS
    t=$dir/tree-$1; mkdir -p "$t/bin"
    printf '#!/bin/sh\n[ "$1" != probe ] || { echo release %s; exit; }\n! grep -qvE "^(%s)$" "$1" 2>/dev/null || { echo unread >> "$1"; exit 9; }\necho %s >> "$1"\n' \
        "$1" "$2" "$1" > "$t/bin/tool"; chmod 755 "$t/bin/tool"; chmod -R o+rX "$t"; echo "$t"
}
publish() { "$here/two-roles.sh" "$program" "$@"; }
runs() { for n in $hosts; do printf ' host-%s: %s' "$n" "$(tail -n 1 "$dir/ticks-$n" 2>/dev/null || true)"; done; echo; }
until_true() { # SECONDS TEXT CALL ...: waits for the hosts' own timers
    for _ in $(seq "$1"); do ! "${@:3}" || return 0; sleep 1; done; say "not within $1 s: $2"; return 1
}
last() { [ "$(tail -n 1 "$dir/ticks-$1" 2>/dev/null)" = "$2" ]; }
all() { for n in $1; do last "$n" "$2" || return 1; done; }
fleet_says() { "$program" fleet "$channel" > "$dir/said"; grep -qF "$1" "$dir/said"; }

first=$(tree first 'own|first|second') second=$(tree second 'own|first|second')
"$program" ship "$channel" "$key" made v1 "$first" says rehearsal > /dev/null
for n in $hosts; do s start "$name-tick-$n.timer"; done
until_true 100 "the first release at each host" all "$hosts" first; "$program" sign "$channel" "$key" made > /dev/null
say "each host runs the first release:"; runs
until_true 100 "a report of each host behind the head" sh -c "! grep -L '\"form\"' '$dir'/channel/hosts/*.json | grep -q ."

targets=$(for n in $hosts; do printf '"host-%s":["camp-%s"],' "$n" "$n"; done)
printf '{"speaks":2,"hears":[1,2],"state":{"reads":[1,2],"writes":2},"recovery":{"speaks":1,"hears":[1,2],"reads":[1,2],"build":"first"},
 "targets":{"inventory":"%s","hosts":{%s}},"build":"second","author":"the rehearsal"}' "$(sha256sum < "$channel" | cut -c 1-64)" "${targets%,}" > "$dir/said.json"
fence=(); [ -z "$deaf" ] || fence=(--fence "host-5 its store is an earlier build")
publish ship "$channel" "$key" made v1 "$second" says "the made cases" --direct "$dir/said.json" "${fence[@]}" | sed 's/^/         /'
echo "a run that reads these files" > "$words/camp-4/KIT-STORE-HOLD"
at="host-1, host-2, host-3"; [ -n "$deaf" ] || at="$at, host-5"
until_true 150 "the release at $at" fleet_says "is installed at $at"
until_true 150 "the word on the hold of host-4" fleet_says "is not installed at host-4"
say "the release lies at each host that reads it, and runs nowhere:"; runs; ! grep -l second "$dir"/ticks-*
grep -F 'is not installed at host-4' "$dir/said" | sed 's/^/         /'

# The campaign on host-4 holds the install too, so the hour of the call is over for that host here.
change() { "$program" fleet "$channel" --json | jq -r '.channels[0].head.kits.made.direct.active.release.generation // "none"'; }
act=("$channel" "$key" made 2 "the made cases passed")
# An earlier store says nothing on the processes there, so no report proves that they hear the release.
[ -z "$deaf" ] || act+=(--behind "host-5 its store is an earlier build")
rm "$words/camp-4/KIT-STORE-HOLD"; until_true 150 "the release at host-4" fleet_says "host-3, host-4"
echo "a run that reads these files" > "$words/camp-4/KIT-STORE-HOLD"
# The call with both results is the one that writes. It is killed ahead of its end.
"$here/two-roles.sh" "$program" activate "${act[@]}" > "$dir/out" 2>&1 & call=$!
for _ in $(seq 2000); do ! tr '\0' ' ' < /proc/$call/cmdline 2>/dev/null | grep -qF ' --looked ' || break; sleep 0.005; done
sleep 0.02; kill -KILL $call 2>/dev/null || true; wait $call 2>/dev/null || true
say "a publisher was killed in its call. In force by the channel: release $(change)"
at=$(date +%s); publish activate "${act[@]}" | sed 's/^/         /'
[ "$(change)" = 2 ]
until_true 100 "the active release at each host without a hold" all "1 2 3 5" second
say "$(($(date +%s) - at)) s behind the call each host runs it that does not hold:"; runs; last 4 first
if [ -n "$deaf" ]; then
    ! "$earlier" advance "$channel" "$key" 2> "$dir/err"; say "the earlier build as the publisher: $(cut -c 1-200 "$dir/err" | sed "s|$dir/||")"
fi
until_true 100 "the names of the hosts" fleet_says "is active, and host-4 has release 1 for camp-4"
sed -n 's/^\(.*is active, and host-4\)/         \1/p' "$dir/said" | cut -c 1-300
rm "$words/camp-4/KIT-STORE-HOLD"; until_true 100 "the active release at host-4" last 4 second; say "the hold has ended:"; runs
"$base-1/program" --top "$base-1" effective camp-1 made | sed 's/^/         /' || true

mv "$base-1/program" "$dir/program"; sleep 5; before=$(wc -l < "$dir/ticks-1"); sleep 5
[ "$(wc -l < "$dir/ticks-1")" = "$before" ]; mv "$dir/program" "$base-1/program"
say "host-1 had no store for ten seconds, and its unit started nothing in that time"

at=$(date +%s); "$program" stop "$channel" "$key" made 2 "it loses rows" | sed 's/^/         /'
until_true 100 "the first release at each host" all "$hosts" first
say "$(($(date +%s) - at)) s behind the stop each host runs the release ahead of it:"; runs
until_true 100 "no host that stays" sh -c "! '$program' advance '$channel' '$key' | grep -F 'release 2'"
! grep -l unread "$dir"/ticks-*; for n in $hosts; do say "host-$n: $(uniq "$dir/ticks-$n" | tr '\n' ' ')"; done
for n in $hosts; do "$base-$n/program" --top "$base-$n" remove > /dev/null; done; say "the stores are removed"
