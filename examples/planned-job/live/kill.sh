#!/bin/sh
# Kills the driver of a live job while its agents are at work, and records what stood.
#
#   kill.sh JOB ACTION ROLE
#
# It waits for the step ACTION of the plan, such as `campaign`, and in it for a session of ROLE, such
# as `worker`, that still runs and has a reply of its model on record. Then it writes JOB/kills/<n>.json,
# with the driver's process, the plan's log by its length and digest, and the open sessions, and sends
# SIGKILL to the driver alone. The sessions are left as they are, as behind a crash of the driver. It
# starts nothing: the runtime does.
set -eu
job=$(cd "$1" && pwd -P) action=$2 role=$3
drive=$job/repo/planning/.drive

# The driver's process where it runs, by its number and its start.
driver() {
    [ -s "$job/driver.starts" ] || return 1
    read -r _ _ pid start <<LINE
$(tail -n 1 "$job/driver.starts")
LINE
    [ "$(sed 's/.*) //' "/proc/$pid/stat" 2>/dev/null | cut -d' ' -f20)" = "$start" ]
}
# The open sessions. A killed one leaves no end.json, so the process that the name ends with has to run still. A
# reply is one with output in the session's own record: an error has none, and a client of the agent's own has
# its record in a directory below.
opened() {
    for dir in "$job"/sessions/*/; do
        name=$(basename "$dir")
        [ -f "$dir/start.json" ] && [ ! -f "$dir/end.json" ] && grep -qs 'agent\.sh' "/proc/${name##*-}/cmdline" || continue
        cat "$dir"/*.jsonl 2>/dev/null | jq -enR '
          any(inputs | fromjson? | .message? | select(.role? == "assistant"); .usage.output? > 0)' >/dev/null || continue
        printf '%s\n' "$name"
    done
}
while :; do
    step=$(find "$drive" -name 'step-*.md' 2>/dev/null | sort | tail -n 1)
    if [ -n "$step" ] && [ -f "$drive/session.json" ] && driver &&
        grep -q "^# Planning step [0-9]*: $action\\b" "$step"; then
        sessions=$(opened)
        ! printf '%s\n' "$sessions" | grep -q -- "-$role-" || break
    fi
    sleep 2
done
n=$(($(find "$job/kills" -name '*.json' | wc -l) + 1))
log=$job/repo/planning/events.jsonl
size=$(stat -c %s "$log")
printf '%s\n' "$sessions" | jq -Rn --arg at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson pid "$pid" --argjson start "$start" \
    --arg step "$(sed -n 1p "$step")" --argjson bytes "$size" --arg digest "$(head -c "$size" "$log" | sha256sum | cut -d' ' -f1)" \
    --argjson steps "$(find "$drive" -name 'step-*.md' | wc -l)" \
    '{at: $at, pid: $pid, start: $start, step: $step, steps: $steps, log_bytes: $bytes, log_sha256: $digest, sessions: [inputs]}' \
    >"$job/kills/$n.json"
kill -KILL "$pid"
cat "$job/kills/$n.json"
