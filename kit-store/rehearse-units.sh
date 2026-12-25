#!/usr/bin/env bash
# Usage: rehearse-units.sh PROGRAM EARLIER. The store upgrades from EARLIER to PROGRAM, then returns to EARLIER.
# Under each build, the script kills a pass during a lay and reports milliseconds until both files show the previous
# release or the `at` value changes. On exit, the script removes its store and units.
set -euo pipefail
new=$(readlink -f "$1") old=$(readlink -f "$2") name=kit-units-rehearsal-$$
dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX"); dir=$(cd "$dir" && pwd -P)
top=$(cd ~ && pwd -P)/.local/share/systemd/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
s() { systemctl --user "$@"; }
say() { printf '%s %s\n' "$(date -u +%T)" "$*"; }
end() {
    status=$?
    [ $status -eq 0 ] || { say FAILED; "$top/program" status "$top" 2>&1 || true
        journalctl --user -u "$name*" -n 30 --no-pager -o cat || true; }
    s stop "$name.timer" "$name.service" 2>/dev/null || true
    rm -rf "$units/$name".* "$units/$name"-*; s daemon-reload
    [ ! -d "$top" ] || { chmod -R u+rwX "$top"; rm -rf "$top"; }
    chmod -R u+rwX "$dir"; rm -rf "$dir"
    exit $status
}
trap 'end' EXIT

camp=$dir/camp hold=$dir/hold held=$dir/held key=$dir/key
mkdir -p "$dir/channel" "$dir/join" "$camp"
printf '{"source":"%s","key":"%s"}' "$dir/channel" "$("$old" key "$key")" > "$dir/channel.json"
printf '#!/bin/sh\n[ ! -e %s ] || { : > %s; sleep 300; }\n' "$hold" "$held" > "$dir/join/after"
chmod 755 "$dir/join/after"
printf '{"campaign":"camp","kit":"made","contract":"v1","checks":{"reads":null},"tree":"%s","after":"after"}' \
    "$camp" > "$dir/join/join.json"
ship() {
    t=$dir/tree-$1; mkdir -p "$t/.kit/checks"; printf "#!/bin/sh\n# %s\n" "$name" > "$t/.kit/checks/reads"
    chmod 755 "$t/.kit/checks/reads"; echo "$1" > "$t/one"; echo "$1" > "$t/two"
    "$old" ship "$dir/channel.json" "$key" made v1 "$t" reads rehearsal > /dev/null
}
ship_self() {
    p=$dir/self-$1/bin/kit-store-$(uname -m); mkdir -p "${p%/*}"; cp "$2" "$p"; echo "$1" >> "$p"; echo "$name" > "$dir/self-$1/mark"
    "$old" ship "$dir/channel.json" "$key" kit-store v1 "$dir/self-$1" self-test rehearsal > /dev/null
}
files() { cat "$camp/one" "$camp/two" 2>/dev/null | tr '\n' ' '; }
laid() { for unit in "$name.service" "$name-back.service" "$name.timer"; do echo "== $unit"; cat "$units/$unit"; done; }
at() { sed -n 's/^  "at": "\(.*\)",$/\1/p' "$top/state.json"; }
is() { [ "$2" = "$3" ] || { say "$1: $2, and $3 was expected"; exit 1; }; }
# systemd refuses a sixth start within 10 s, and it counts the starts by the timer too. `reset-failed` sets the count to 0.
begin() { s reset-failed "$name.service"; s start "$@" "$name.service"; }
pass() {
    begin; is "the pass" "$(s show -p Result --value "$name.service")" success
}
runs() {
    for _ in $(seq 12); do
        pass; if cmp -s <(head -c "$(stat -L -c %s "$1")" "$top/program") "$1"; then return; fi
    done
    say "the store does not take $1"; exit 1
}
killed() {
    rm -f "$held"; : > "$hold"; ship "$1"; begin --no-block
    for _ in $(seq 900); do [ ! -e "$held" ] || break; sleep 0.1; done
    is "the files in the lay" "$(files)" "$1 $1 "; before=$(at) start=$(date +%s%N)
    s kill -s KILL "$name.service"; rm "$hold"
    for _ in $(seq 1800); do
        if [ "$(files)" = "$(($1 - 1)) $(($1 - 1)) " ] || [ "$(at)" != "$before" ]; then break; fi; sleep 0.05
    done
    took=$((($(date +%s%N) - start) / 1000000))
    # The kill ends the service a moment behind the undo, and a start in between would share its end.
    while [ "$(s show -p ActiveState --value "$name.service")" = deactivating ]; do sleep 0.05; done
}
timed() {
    before=$(at); for _ in $(seq 90); do [ "$(at)" = "$before" ] || break; sleep 1; done
    [ "$(at)" != "$before" ]
}

ship 1
"$old" --top "$top" --host "$name" setup "$dir/channel.json" "$dir/join/join.json" > /dev/null
undo() { s show -p ExecStopPost --value "$name.service" | sed "s/ ; start_time.*//"; }
is "the first lay" "$(files)" "1 1 "; laid > "$dir/earlier"; earlier=$(undo); timed; say "the earlier build lays release 1"
killed 2; pass; is "the next lay" "$(files)" "2 2 "
say "the earlier build: $took ms from the kill of a lay to whole files"

ship_self new "$new"; runs "$new"; pass; laid > "$dir/new"
grep -qx "ExecStopPost=-$top/program undo $top" "$dir/new"
s show -p ExecStopPost --value "$name.service" | grep -q "program undo $top"
for unit in "$name.service" "$name-back.service" "$name.timer"; do
    is "$unit needs a reload" "$(s show -p NeedDaemonReload --value "$unit")" no
done
say "the new build runs, and the manager has read its units"
timed; say "the timer goes on by itself"
killed 3; is "the last pass" "$(at)" "$before"; is "the files behind the kill" "$(files)" "2 2 "
say "the new build: $took ms from the kill of a lay to whole files, with no pass in between"
[ "$took" -lt 10000 ]; pass; is "the next lay" "$(files)" "3 3 "

echo Nice=9 >> "$units/$name-back.service"; s daemon-reload; laid > "$dir/changed"; pass
"$top/program" status "$top" > "$dir/status"; grep "$name-back.service was changed by hand" "$dir/status"
is "the changed units" "$(laid | sha256sum)" "$(sha256sum < "$dir/changed")"
sed -i '$d' "$units/$name-back.service"; s daemon-reload

ship_self back "$old"; runs "$old"; is "the units" "$(laid | sha256sum)" "$(sha256sum < "$dir/earlier")"
pass; is "the files" "$(files)" "3 3 "; is "the units" "$(laid | sha256sum)" "$(sha256sum < "$dir/earlier")"
is "the manager's undo" "$(undo)" "$earlier"
say "the earlier build runs again with its own units, byte for byte"
"$old" --top "$top" remove > /dev/null; [ ! -e "$top" ]
[ -z "$(find "$units" -maxdepth 1 -name "$name*")" ]; say "the store and its units are removed"
