#!/bin/sh
# The factory's clock over one live job: it asks the runtime for the duty "the driver of the plan
# runs, or the plan has ended" at each interval, until the plan has ended.
#
#   keep.sh JOB
#
# Run it with factory-runtime on the PATH, and TEMPORAL_ADDRESS and TEMPORAL_NAMESPACE naming the
# server of a worker that runs ../apply.sh and ../verify.sh. Each ask has an id of its own, and its
# request, instructions, attempts and result stand under JOB/runtime. This program answers for the
# duty's owner at once. It starts no driver: the applier alone does. Beside each ask it runs ticket.sh,
# for the plan's pieces that are out as tickets.
#
# It ends at 0 where the plan is closed, at 3 where only stops are left or the spend reached its limit, and
# at 1 behind three failed asks in a row. A ticket's own time is ticket.sh's to hold: a landing that
# does not come becomes a stop of the plan. Where the plan waits longer than its two sessions and
# LANDING_SECONDS can take, this ends at 3 as well.
set -eu
here=$(cd "$(dirname "$0")" && pwd -P)
job=$(cd "$1" && pwd -P)
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
cd "$job/runtime"
say() { printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$1" | tee -a "$job/keep.log"; }

# Asks once under the id $1. Its status is that of the request.
ask() {
    jq --arg id "$1" --arg target "$job" --arg owner "$OWNER" --arg successor "$SUCCESSOR" \
        '.id = $id | .target = $target | .owner = $owner | .successor = $successor | .result = ($id + "/result.json")' \
        "$here/../request.json" >"$1.json"
    mkdir -p "$1"
    factory-runtime request "$1.json" >"$1/request.log" 2>&1 &
    request=$!
    until grep -qx -- '- authority: 1' "$1/assignments/$OWNER/$1.md" 2>/dev/null; do
        kill -0 "$request" 2>/dev/null || break
        sleep 1
    done
    factory-runtime answer --request "$1" --as "$OWNER" >"$1/answer.log" 2>&1 || true
    wait "$request"
}

failed=0 waiting=
n=$(find . -maxdepth 1 -name '*.json' | wc -l)
while :; do
    n=$((n + 1))
    id=$(basename "$job")-$n
    if ask "$id"; then
        failed=0
        evidence=$(jq -r .evidence "$id/result.json")
        driver=$(sed -n 's/^- driver: //p' "$evidence")
        plan=$(sed -n 's/^- plan: //p' "$evidence")
        say "$id driver $driver plan $plan"
        case $driver:$plan in
        none:done) exit 0 ;;
        none:stopped | none:stuck) exit 3 ;;
        none:wait)
            waiting=${waiting:-$(date +%s)}
            [ $(($(date +%s) - waiting)) -lt $((LANDING_SECONDS + 3 * STEP_SECONDS)) ] || { say "the plan waited too long for a ticket"; exit 3; }
            ;;
        *) waiting= ;;
        esac
    else
        failed=$((failed + 1))
        say "$id failed, $failed in a row: $(tail -n 1 "$id/request.log")"
        [ "$failed" -lt 3 ] || exit 1
    fi
    flock -n "$job/tickets/lock" sh "$here/ticket.sh" "$job" >>"$job/tickets/log" 2>&1 &
    sleep "$INTERVAL"
done
