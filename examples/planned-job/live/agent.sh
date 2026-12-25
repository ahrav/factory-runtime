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
#
# A call that the host gave no credentials is no answer of a provider. The same session waits and goes on,
# for OUTAGE_SECONDS at most, and outages.log holds each outage. Behind that time the session ends at
# status 69: the driver records a stop of the step's piece behind a second such session, and ticket.sh
# one of the ticket's piece at once.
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

# How many replies the session holds that are no error.
replies() {
    find "$dir" -name '*.jsonl' -type f -exec awk 1 {} + | jq -nR '
      [inputs | fromjson? | select(.type == "message") | .message | select(.role == "assistant" and .errorMessage == null)] | length'
}

stamp() { date -u -d "@$1" +%Y-%m-%dT%H:%M:%SZ; }
outage() { echo "$(stamp "$(date +%s)") $(basename "$dir"): $1" >>"$job/outages.log"; }

# A busy provider is no answer: the same session goes on behind a pause, up to four times. ENDED tells
# it from a stop, by the output of the session so far, and only its word `transient` goes on. A want of
# credentials takes its word `other` and the client's own error, so a stop is never asked again. The output of
# each run is printed as the run ends, so that hold.sh finds it also where this script is killed in a pause.
tries=0 busy=0 since='' heard=0 without=0
set -- -- "$prompt"
while :; do
    code=0 begun=$(date +%s)
    client "$@" >"$dir/run.log" 2>&1 || code=$?
    error=$(last | jq -r '.error // empty')
    [ -z "$error" ] || { [ "$code" -ne 0 ] || code=1; printf '\n%s\n' "$error" >>"$dir/run.log"; }
    tee -a "$dir/output.log" <"$dir/run.log"
    count=$(replies)
    if [ -n "$since" ] && [ "$count" -gt "$heard" ]; then
        outage "the model answers again; there were no credentials from $(stamp "$since") to $(stamp "$begun")"
        without=$((without + begun - since)) since=''
    fi
    heard=$count
    [ "$code" -ne 0 ] || break
    word=$("$ENDED" end --root "$job/holds" "$dir/output.log") || break
    if [ "$word" = transient ] && [ "$busy" -lt 4 ]; then
        busy=$((busy + 1)) pause=$busy cause='The provider was busy.'
    elif [ "$word" = other ] && [ -n "${NO_CREDENTIALS:-}" ] && printf '%s\n' "$error" | grep -Eq -- "$NO_CREDENTIALS"; then
        at=$(date +%s)
        [ -n "$since" ] || { since=$at lacked=0; outage "no credentials for the model: $error"; }
        if [ $((at - since)) -ge "$OUTAGE_SECONDS" ]; then
            code=69 without=$((without + at - since))
            said="no credentials for the model from $(stamp "$since") to $(stamp "$at"), so this session ends: $error"
            outage "$said"
            echo "agent.sh: $said" | tee -a "$dir/output.log"
            break
        fi
        lacked=$((lacked + 1)) pause=$((lacked < 5 ? lacked : 5)) cause='The host had no credentials for the model.'
    else
        break
    fi
    tries=$((tries + 1))
    sleep $((pause * ${PAUSE_SECONDS:-60}))
    set -- --continue -- "$cause Go on from where you stopped."
done
rm "$dir/run.log"
jq -n --argjson last "$(last)" --arg ended "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson status "$code" --argjson tries "$tries" \
    --argjson without "$without" '{ended: $ended, status: $status, waits: $tries, without_credentials: $without} + $last' >"$dir/end.json"
exit "$code"
