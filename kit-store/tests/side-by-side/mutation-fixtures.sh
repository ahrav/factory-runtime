#!/usr/bin/env bash
set -euo pipefail
source ./review-fixture.sh init_only
new pool
script tally 'echo "+ $CAMPAIGN" >> "$HOME/counts"; sleep .6; echo "- $CAMPAIGN" >> "$HOME/counts"'
for pair in a-left b-right c-left d-right e-left f-right; do launch "${pair%-*}" "${pair#*-}" tally; done
release rl; release rr; ship left rl; ship right rr; on pass >/dev/null
printf 'mixed-kit '
awk '$1 == "+" {++n; if (n>max) max=n} $1 == "-" {--n} END {print "peak="max", remaining="n}' counts
new history
script fail_later 'test "$(head -1 "$TREE/version")" -lt 3'; script other 'sleep .15'
launch a tool fail_later; launch b tool other
for v in 1 2 3; do release "r$v"; echo "$v" > "r$v/version"; ship tool "r$v"; on pass >/dev/null; done
printf 'after two good releases followed by one bad: '
jq -c '{previous:.previous.generation,exercised:.exercised.generation,failed,tries:.failure.attempts}' store/store/a.tool/subscriptions/a/tool/selection.json
