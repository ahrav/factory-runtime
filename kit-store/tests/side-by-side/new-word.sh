#!/usr/bin/env bash
set -eu
source ./review-fixture.sh init_only
new word
script in_a 'echo a >> "$HOME/ran-a"; n=0; while [ ! -e "$HOME/finish" ] && [ "$n" -lt 300 ]; do n=$((n+1)); sleep .02; done; test -e "$HOME/repaired"'
script in_b 'echo b >> "$HOME/ran-b"; n=0; while [ ! -e "$HOME/finish" ] && [ "$n" -lt 300 ]; do n=$((n+1)); sleep .02; done'
launch a tool in_a; launch b tool in_b
mkdir -p words/a; ln -s "$HOME/words" store/words
release rt; ship tool rt
"$bin" --no-units --top "$HOME/store" --host made pass >/dev/null & p=$!
for i in $(seq 1 100); do [[ -f ran-a && -f ran-b ]] && break; sleep .01; done
printf 'while a still running, b started=%s\n' "$(test -f ran-b && echo yes || echo no)"
echo 'campaign maintenance' > words/a/KIT-STORE-HOLD; touch finish; wait "$p"
printf 'a calls after failed check and new hold: %s; selected=%s\n' "$(wc -l < ran-a)" "$(a/tool 2>/dev/null)"
touch repaired; sleep .1; echo 'rest: tool 1' > words/a/KIT-STORE-REST-now
on pass >/dev/null; printf 'a calls after rest: %s; selected=%s\n' "$(wc -l < ran-a)" "$(a/tool 2>/dev/null)"
