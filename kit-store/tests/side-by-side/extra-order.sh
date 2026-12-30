#!/usr/bin/env bash
set -euo pipefail
source ./review-fixture.sh init_only
new dependency
launch a feeder any; mkdir -p dest
script ready "\"$HOME/a/feeder\" | grep -qx new"
enroll b client any "\"tree\":\"$HOME/dest\",\"ready\":\"ready\""
release rc; ship client rc; on pass >/dev/null; test ! -e dest/bin/start
release rf; ship feeder rf; on pass >/dev/null
printf 'single due, dependent ready: a=%s, b=%s\n' "$(a/feeder)" "$(if [[ -x dest/bin/start ]]; then dest/bin/start; else echo absent; fi)"
status
new cut
script pause 'n=0; echo "$CAMPAIGN" >> "$HOME/entered"; while [ ! -e "$HOME/end" ] && [ "$n" -lt 500 ]; do n=$((n+1)); sleep .02; done'
for c in a b c d e f; do launch "$c" tool pause; done
release rr; ship tool rr
"$bin" --no-units --top "$HOME/store" --host made pass >/dev/null & p=$!
for i in $(seq 1 200); do [[ -e entered ]] && [[ $(wc -l < entered) -ge 4 ]] && break; sleep .01; done
kill -KILL "$p"; wait "$p" 2>/dev/null || :; touch end
printf 'cut while first wave ran:'
for c in a b c d e f; do
  path="store/store/$c.tool/subscriptions/$c/tool/selection.json"
  count=0; if [[ -f $path ]]; then count=$(jq -r '.failure.attempts // 0' "$path"); fi
  printf ' %s=%s' "$c" "$count"
done
printf '\n'; on pass >/dev/null
