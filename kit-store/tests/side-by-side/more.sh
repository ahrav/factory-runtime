#!/usr/bin/env bash
set -euo pipefail
mode=${1:?}
source ./review-fixture.sh init_only
case $mode in
cache)
  new cache
  script verify 'rm -f "$HOME/font-index"; "$TREE/bin/start" build && grep -qx built "$HOME/font-index"; rc=$?; rm -f "$HOME/font-index"; exit "$rc"'
  launch a renderer verify; launch b preview verify
  release ra; release rb
  script ra/bin/start 'if [ "${1:-}" = build ]; then sleep .2; echo built > "$HOME/font-index"; sleep .8; else echo renderer; fi'
  script rb/bin/start 'if [ "${1:-}" = build ]; then sleep .5; else echo preview; fi'
  ship renderer ra; ship preview rb; on pass >/dev/null
  printf 'render cache: a=%s, b=%s\n' "$(a/renderer 2>/dev/null)" "$(b/preview 2>/dev/null)"
  status ;;
fds)
  for lim in 14 16 18 20 22 24 26 28 32; do
    new "fds$lim"; mkdir dest
    script ready "test -e '$HOME/open'"; script slow 'sleep .35'
    enroll e resting any "\"tree\":\"$HOME/dest\",\"ready\":\"ready\""
    release rr; ship resting rr; on pass >/dev/null
    for c in a b c d; do launch "$c" busy slow; done
    release rb; ship busy rb; touch open
    (ulimit -Sn "$lim"; on pass) > outcome 2>&1 || :
    printf 'fds=%s, ready campaign e=%s, active check campaigns=' "$lim" "$(if [[ -e dest/bin/start ]]; then dest/bin/start; else echo absent; fi)"
    for c in a b c d; do printf '%s ' "$("$c/busy" 2>/dev/null)"; done; printf '\n'
    if [[ ! -e dest/bin/start ]]; then on status | grep -E '^(e |e:|fault since )' || :; fi
  done ;;
locks)
  new locks
  script during 'echo "$CAMPAIGN $$" >> "$HOME/workers"; n=0; while [ ! -e "$HOME/open" ] && [ "$n" -lt 350 ]; do n=$((n+1)); sleep .02; done'
  for c in a b c d; do launch "$c" tool during; done
  release rr; ship tool rr
  "$bin" --no-units --top "$HOME/store" --host made pass >/dev/null & p=$!
  for i in $(seq 1 300); do [[ -s workers ]] && [[ $(wc -l < workers) -ge 4 ]] && break; sleep .01; done
  printf 'active verifiers: %s\n' "$(wc -l < workers)"
  for file in store/pass.lock store/store/a.tool/subscriptions/a/tool/installation.lock store/store/a.tool/publication-tool.lock; do
    if flock -n "$file" true; then printf 'free %s\n' "$file"; else printf 'locked %s\n' "$file"; fi
  done
  bad=0
  while read -r c pid; do
    for fd in /proc/"$pid"/fd/*; do if [[ $(readlink "$fd" || :) = *.lock ]]; then bad=$((bad+1)); fi; done
  done < workers
  printf 'lock descriptors visible in the test processes: %s\n' "$bad"
  on leave b tool > left & l=$!
  sleep .05
  if kill -0 "$l" 2>/dev/null; then echo 'leave waiting'; else echo 'leave completed during checks'; fi
  kill -KILL "$p"; wait "$p" 2>/dev/null || :; wait "$l"; touch open
  printf 'leave after kill: %s\n' "$(head -1 left)"
  on pass >/dev/null
  for c in a b c d; do printf '%s -> %s\n' "$c" "$("$c/tool" 2>/dev/null)"; done ;;
restore)
  new restore; script fail 'echo "$CAMPAIGN" >> "$HOME/calls"; exit 4'
  launch a tool fail; launch b tool any; release rr; ship tool rr
  FAIL_RENAME_TO="$HOME/store/store/a.tool/subscriptions/a/tool/selection.json" LD_PRELOAD="$CARGO_TARGET_DIR/one-fault.so" "$bin" --no-units --top "$HOME/store" --host made pass >/dev/null
  printf 'after one pass: calls=%s\n' "$(tr '\n' ',' < calls)"; status
  on pass >/dev/null
  printf 'after next pass: calls=%s\n' "$(tr '\n' ',' < calls)"; status ;;
esac
