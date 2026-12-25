#!/bin/sh
# Starts one live agent of the job JOB, and keeps its record.
#
#   agent.sh JOB step|worker|ticket
#   agent.sh JOB seat MODEL LEVEL
#
# The driver starts a step by it, a campaign a worker, the panel a seat, and ticket.sh a ticket. The
# planning plugin's hold.sh stands in front, so a session that its provider ended is answered: the
# same work gets no further session. A session starts only while the spend is below the limit.
#
# The session runs in a box: the login's home and /run/user are empty but for the settings' READ
# and WRITE, and the directories of HIDE are empty, so an agent holds no credential of the code host and
# sees no other work of the host; the job's authority, settings, programs and meter are read-only. Its record is the directory sessions/<time>-<role>-<pid>: what it was
# asked (start.json), the client's record of each reply (*.jsonl), and how it ended (end.json). The
# client's own error stands at the end of the output, where hold.sh reads it.
set -eu
here=$(cd "$(dirname "$0")" && pwd -P)
held=
if [ "$1" = --held ]; then held=1; shift; fi
job=$1 role=$2
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
if [ -z "$held" ]; then
    exec sh "$HOLD" "$job/holds" "'$ENDED' end --root '$job/holds' \"\$HOLD_LOG\"" \
        sh "$here/agent.sh" --held "$@"
fi

case $role in
step) agent=$AGENT brief=$PLANNING_BRIEF work="$PLANNING_ACTION $PLANNING_NODE"
    prompt="You are one session of an unattended job. Read the file $brief to its end and do the one step it describes, by the rules it states. The program campaign is on the PATH. Wait for each command you start. Search only below the current directory and the paths that the brief names, never the whole file system." ;;
worker) agent=$WORKER brief=$CAMPAIGN_BRIEF work=$CAMPAIGN_TASK
    prompt="You are a worker of a campaign. Read the brief at $brief to its end and do exactly the task it describes. Work only inside the current directory, and never search the whole file system. Write the result file at $CAMPAIGN_RESULT when you are done, and end." ;;
seat) agent="- $3 $4" brief=$PANEL_BRIEF work=$PANEL_SUBJECT
    prompt="You hold one seat of a panel. Read the brief at $brief to its end, read the sources it names, and write your vote as the JSON file $PANEL_VOTE. Change no other file. End when the vote is written." ;;
ticket) agent=$WORKER brief=$TICKET_BRIEF work="ticket $PLANNING_NODE"
    prompt="You build one ticket. Read $brief to its end. The current directory is a clone of the repository at the ticket's base, on the ticket's own branch. Follow the repository's own agent instructions, make the change with its tests, run the checks that the ticket names, and commit. Push nothing, open no pull request and write to nobody. Never search the whole file system. End when the work is committed." ;;
*) echo "agent.sh: no role $role" >&2; exit 64 ;;
esac
# shellcheck disable=SC2086 # Family, model and level are three words.
set -- $agent
model=$2 level=$3

spent=$(sh "$here/spent.sh" "$job") || { echo 'agent.sh: the spend cannot be read, so no session starts'; exit 75; }
awk -v s="$spent" -v l="$LIMIT_USD" 'BEGIN { exit !(s < l) }' || {
    echo "agent.sh: the spend of $spent USD with its reserve reached the limit of $LIMIT_USD USD, so no session starts"
    exit 75
}

dir=$job/sessions/$(date -u +%Y%m%dT%H%M%SZ)-$role-$$
mkdir "$dir"
cp "$brief" "$dir/brief.md"
jq -n --arg role "$role" --arg model "$model" --arg level "$level" --arg work "$work" --arg seat "${PANEL_SEAT:-}" \
    --arg run "${CAMPAIGN_RUN_KEY:-}" --arg started "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --arg cwd "$PWD" \
    '{role: $role, model: $model, level: $level, work: $work, seat: $seat, run: $run, started: $started, cwd: $cwd}' >"$dir/start.json"

# Runs a command in the box. A session that starts inside another one's box is in it already.
box() {
    if [ -n "${JOB_BOX:-}" ]; then
        "$@"
        return
    fi
    for path in settings authority.json request.md driver state meter runtime kills client/models.json client/settings.json; do
        set -- --ro-bind "$job/$path" "$job/$path" "$@"
    done
    set -- --bind "$job" "$job" "$@"
    for path in $WRITE; do set -- --bind "$path" "$path" "$@"; done
    for path in $READ "$here"; do set -- --ro-bind "$path" "$path" "$@"; done
    for path in ${HIDE:-}; do set -- --tmpfs "$path" "$@"; done
    login=$(readlink -f "$(getent passwd "$(id -u)" | cut -d: -f6)")
    bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp --tmpfs /run/user --tmpfs "$login" \
        --setenv JOB_BOX 1 --setenv PI_CODING_AGENT_DIR "$job/client" --chdir "$PWD" --die-with-parent "$@"
}

# One run of the client. Its own retry is off, so that no stop of a provider is asked again.
client() {
    box "$CLIENT" --print --model "$PROVIDER/$model" --thinking "$level" --session-dir "$dir" --no-extensions --no-skills \
        --no-prompt-templates --no-mcp --no-approve --tools read,bash,edit,write,grep,find,ls "$@" </dev/null
}

# How the client says that the last reply ended. A session with no reply has no word.
last() {
    find "$dir" -name '*.jsonl' -type f -exec awk 1 {} + | jq -nRc '
      [inputs | fromjson? | select(.type == "message") | .message | select(.role == "assistant")] | last
      | {stop: (.stopReason // null), error: (.errorMessage // null)}'
}

# A busy provider is no answer: the same session goes on behind a pause, up to four times. ENDED tells
# it from a stop, by the output of the session so far, and only its word `transient` goes on. The output of each run is
# printed as the run ends, so that hold.sh finds it also where this script is killed in a pause.
tries=0
set -- -- "$prompt"
while :; do
    code=0
    client "$@" >"$dir/run.log" 2>&1 || code=$?
    error=$(last | jq -r '.error // empty')
    [ -z "$error" ] || { [ "$code" -ne 0 ] || code=1; printf '\n%s\n' "$error" >>"$dir/run.log"; }
    tee -a "$dir/output.log" <"$dir/run.log"
    [ "$code" -ne 0 ] && [ "$tries" -lt 4 ] || break
    [ "$("$ENDED" end --root "$job/holds" "$dir/output.log")" = transient ] || break
    tries=$((tries + 1))
    sleep $((tries * ${PAUSE_SECONDS:-60}))
    set -- --continue -- "The provider was busy. Go on from where you stopped."
done
rm "$dir/run.log"
jq -n --argjson last "$(last)" --arg ended "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson status "$code" --argjson tries "$tries" \
    '{ended: $ended, status: $status, waits: $tries} + $last' >"$dir/end.json"
exit "$code"
