#!/bin/sh
# The meter of a live job: prints what its sessions have cost so far, in USD, with the reserve.
#
#   spent.sh JOB
#
# Each session of agent.sh keeps the client's own record of its replies, and each reply its tokens
# and its cost at the client's price table. The meter adds up every reply of every session: the
# plan's steps, the seats, the campaigns' tasks and the tickets. RESERVE_USD of the settings stands
# on top, for the replies that the open sessions get before the next reading.
#
# It fails, which the driver takes as spent, where a reply has tokens and no price, and where the
# sum is below an earlier one: then a record of a session is gone. The sums stand in meter/log,
# which no agent's box can write.
set -eu
job=$1
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
sum=$(find "$job/sessions" -name '*.jsonl' -type f -exec awk 1 {} + | jq -nR '
  [inputs | fromjson? | select(.type == "message") | .message | select(.role == "assistant") | .usage // empty
    | {tokens: ((.input // 0) + (.output // 0) + (.cacheRead // 0) + (.cacheWrite // 0)), usd: (.cost.total // 0)}]
  | if any(.[]; .tokens > 0 and .usd <= 0) then error("a reply has tokens and no price") else ([.[].usd] | add // 0) end')
last=0
[ ! -s "$job/meter/log" ] || last=$(tail -n 1 "$job/meter/log" | cut -d' ' -f2)
awk -v s="$sum" -v l="$last" 'BEGIN { exit !(s >= l - 0.000001) }' || {
    echo "spent.sh: the sessions' records add up to $sum USD, below the earlier $last: a record is gone" >&2
    exit 1
}
[ ! -w "$job/meter" ] || printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$sum" >>"$job/meter/log"
awk -v s="$sum" -v r="$RESERVE_USD" 'BEGIN { printf "%.4f\n", s + r }'
