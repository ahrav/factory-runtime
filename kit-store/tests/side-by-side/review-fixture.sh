#!/usr/bin/env bash
set -euo pipefail
ulimit -n 8192
umask 022
bin=$(realpath "$CARGO_TARGET_DIR/debug/kit-store")
root=$(realpath "$(mktemp -d "$CARGO_TARGET_DIR/review.XXXXXXXX")")
trap 'chmod -R u+rwX "$root"; rm -rf "$root"' EXIT
export PI_SESSION_ID=fixture-author
unset XDG_RUNTIME_DIR
on() { "$bin" --no-units --top "$HOME/store" --host made "$@"; }
script() { { printf '#!/bin/sh\n'; printf '%s\n' "$2"; } >"$1"; chmod 755 "$1"; }
new() {
  export HOME="$root/$1" TMPDIR="$root/$1/tmp" XDG_STATE_HOME="$root/$1/state" XDG_CONFIG_HOME="$root/$1/config"
  mkdir -p "$HOME/channel" "$TMPDIR"
  cd "$HOME"
  key="$HOME/test-key" ch="$HOME/channel.json"
  pub=$("$bin" key "$key")
  printf '{"source":"%s/channel","key":"%s"}\n' "$HOME" "$pub" > "$ch"
  script any 'exit 0'
  on setup "$ch" > /dev/null
}
enroll() {
  local c=$1 k=$2 test=$3 fields=$4
  printf '{"campaign":"%s","kit":"%s","contract":"v1","checks":{"any":"%s"},%s}\n' "$c" "$k" "$test" "$fields" > join.json
  on enroll "$HOME/join.json" > /dev/null
}
launch() {
  local c=$1 k=$2 check=$3
  mkdir -p "$c"
  script "$c/$k" 'echo own'
  enroll "$c" "$k" "$check" "\"programs\":{\"$HOME/$c/$k\":\"bin/start\"}"
}
ship() { "$bin" ship "$ch" "$key" "$1" v1 "$HOME/$2" any > /dev/null; }
release() { mkdir -p "$1/bin"; script "$1/bin/start" 'echo new'; }
status() { on status | grep -E '^(a |b |c |box |a:|b:|box:|fault since )' || :; }

case ${1:-all} in all|gated)
new gated
script try 'echo "$CAMPAIGN" >> "$HOME/tries"; if [ -e "$HOME/warm" ]; then exit 0; fi; touch "$HOME/warm"; exit 1'
launch a tool try
launch b tool any
mkdir -p "$HOME/words/b"; ln -s "$HOME/words" "$HOME/store/words"
printf 'busy\n' > "$HOME/words/b/KIT-STORE-HOLD"
release r1; ship tool r1; on pass >/dev/null
printf 'held neighbour: a=%s, b=%s; calls=%s\n' "$(a/tool 2>/dev/null)" "$(b/tool 2>/dev/null)" "$(tr '\n' ',' < tries)"
status
;; esac

case ${1:-all} in all|hook)
new hook
script afast 'sleep 0.25'
script checkb 'mkdir "$HOME/port" || exit 3; echo "check b owns resource" >> "$HOME/events"; sleep 1.5; rmdir "$HOME/port"; echo "check b released resource" >> "$HOME/events"'
script after "echo 'after a requests resource' >> '$HOME/events'; mkdir '$HOME/port' || exit 7; rmdir '$HOME/port'"
mkdir -p dest
enroll a tool afast "\"tree\":\"$HOME/dest\",\"after\":\"after\""
launch b tool checkb
release r1; ship tool r1; on pass >/dev/null
printf 'hook contention: a=%s, b=%s; %s\n' "$(if [ -x dest/bin/start ]; then dest/bin/start; else echo absent; fi)" "$(b/tool)" "$(tr '\n' ';' < events)"
status
;; esac

case ${1:-all} in all|handoff)
new handoff
script ready "test ! -e '$HOME/hold-alpha'"
mkdir -p dest
enroll box alpha any "\"tree\":\"$HOME/dest\",\"ready\":\"ready\""
enroll box zeta any "\"tree\":\"$HOME/dest\""
launch c zeta any
mkdir r1; echo base > r1/alpha; echo alpha > r1/moving; ship alpha r1; on pass >/dev/null
[[ $(<dest/moving) = alpha ]]
mkdir r2; echo second > r2/alpha; touch hold-alpha; ship alpha r2; on pass >/dev/null
[[ $(<dest/moving) = alpha ]]
release rz; echo zeta > rz/moving; ship zeta rz; rm hold-alpha; on pass >/dev/null
printf 'path handoff: alpha=%s, moving=%s\n' "$(<dest/alpha)" "$(if [ -f dest/moving ]; then head -1 dest/moving; else echo absent; fi)"
status
;; esac

case ${1:-all} in all|move)
new move
mkdir -p dest1 old new
printf '%s\n' "$HOME/old" > where
script live "head -1 '$HOME/where'"
script switches "echo '$HOME/new' > '$HOME/where'"
enroll box alpha any "\"tree\":\"$HOME/dest1\",\"after\":\"switches\""
enroll box zeta any '"tree_from":"live"'
mkdir ra rz; echo triggers-change > ra/config; echo zeta-release > rz/tool
ship alpha ra; ship zeta rz; on pass >/dev/null
printf 'moving directory: active-dir=%s; old/tool=%s; new/tool=%s\n' "$(basename "$(<where)")" "$(if [ -f old/tool ]; then head -1 old/tool; else echo absent; fi)" "$(if [ -f new/tool ]; then head -1 new/tool; else echo absent; fi)"
status
;; esac
