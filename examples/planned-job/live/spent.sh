#!/bin/sh
# The meter of a live job: prints what its sessions have cost so far, in USD, with the reserve.
#
#   spent.sh JOB
#
# Each session of agent.sh keeps the client's own record of its replies, and each reply its tokens
# and its cost at the client's price table. The meter adds up every reply of every session: the
# plan's steps, the seats, the campaigns' tasks, the tickets and the agents that one of them started,
# also by a client of its own past agent.sh. RESERVE_USD of the settings stands
# on top, for the replies that the open sessions get before the next reading.
#
# It fails, which the driver takes as spent, where a record does not read, where a reply has tokens and no
# price, and where the sum is below an earlier one: then a record of a session is gone. The earlier sums stand
# in meter/log, which no agent's box can write, and the highest of them is read ahead of the records: a sum of
# another call, taken meanwhile, says nothing about this one. With METER_UNKEPT set it keeps no line of its reading.
set -eu
job=$1
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
last=0
[ ! -s "$job/meter/log" ] || last=$(awk '$2 + 0 > most + 0 { most = $2 } END { print most == "" ? 0 : most }' "$job/meter/log")
sum=$(for place in "$job/sessions" "$job/client/sessions"; do
    [ ! -d "$place" ] || find "$place" -ignore_readdir_race -name '*.jsonl' -type f -exec awk 1 {} + || echo unread
done | jq -nR '
  [inputs | if . == "unread" then error("a record does not read") else . end | fromjson? | select(.type == "message") | .message | select(.role == "assistant") | .usage // empty
    | {tokens: ((.input // 0) + (.output // 0) + (.cacheRead // 0) + (.cacheWrite // 0)), usd: (.cost.total // 0)}]
  | if any(.[]; .tokens > 0 and .usd <= 0) then error("a reply has tokens and no price") else ([.[].usd] | add // 0) end')
awk -v s="$sum" -v l="$last" 'BEGIN { exit !(s >= l - 0.000001) }' || {
    echo "spent.sh: the sessions' records add up to $sum USD, below the earlier $last: a record is gone" >&2
    exit 1
}
[ ! -w "$job/meter" ] || [ -n "${METER_UNKEPT:-}" ] || printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$sum" >>"$job/meter/log"
awk -v s="$sum" -v r="$RESERVE_USD" 'BEGIN { printf "%.4f\n", s + r }'
