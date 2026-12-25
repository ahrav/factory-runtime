#!/bin/sh
# Starts one live agent of the job JOB, and keeps its record.
#
#   agent.sh JOB step|worker|ticket
#   agent.sh JOB seat MODEL LEVEL
#   agent.sh JOB fresh BRIEF
#
# The driver starts a step by it, a campaign a worker, the panel a seat, and ticket.sh a ticket. An agent
# starts another one by the role `fresh`, which reads the file BRIEF, changes nothing and prints its report. The
# planning plugin's hold.sh stands in front, so a session that its provider ended is answered: the
# same work gets no further session. A session starts only while the spend is below the limit.
#
# All of it runs in the box of box.sh, so an agent holds no credential of the code host and sees no other
# work of the host. Its record is the directory sessions/<time>-<role>-<pid>: what it was
# asked (start.json), the client's record of each reply (*.jsonl), and how it ended (end.json). The
# client's own error stands at the end of the output, where hold.sh reads it.
#
# A client that the agent started by itself, past this program, leaves its records in `strays` there. The
# meter counts them, and a stop of a provider among them ends this session as its own would.
#
# A call that reached no model is no answer of a provider. The same session waits and goes on, for
# OUTAGE_SECONDS at most, and outages.log holds each outage. Behind that time the session ends at status
# 69. A step then leaves an event of the outage in the plan's log, so the driver does not count it as a
# session that changed nothing, and takes the step again until its own limit of repeats. ticket.sh records
# a stop of the ticket's piece.
set -eu
here=$(cd "$(dirname "$0")" && pwd -P)
held=
if [ "$1" = --held ]; then held=1; shift; fi
if [ -z "${JOB_BOX:-}" ]; then
    # This process stays in front of the box, which ends with it.
    code=0
    sh "$here/box.sh" "$1" sh "$here/agent.sh" "$@" || code=$?
    exit "$code"
fi
job=$1 role=$2
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
if [ -z "$held" ]; then
    # The mark of an open step is the step's own session's, so an agent that one starts leaves it alone.
    [ "$role" != fresh ] || unset PLANNING_BRIEF
    exec sh "$HOLD" "$job/holds" "'$ENDED' end --root '$job/holds' \"\$HOLD_LOG\"" \
        sh "$here/agent.sh" --held "$@"
fi

tools=read,bash,edit,write,grep,find,ls
others="Where you need another agent, such as a fresh reviewer, write its brief to a file and run: sh '$here/agent.sh' '$job' fresh FILE. It reads, changes nothing and prints its report. Start no agent client in another way."
case $role in
step) agent=$AGENT brief=$PLANNING_BRIEF work="$PLANNING_ACTION $PLANNING_NODE"
    prompt="You are one session of an unattended job. Read the file $brief to its end and do the one step it describes, by the rules it states. The program campaign is on the PATH. Wait for each command you start. Search only below the current directory and the paths that the brief names, never the whole file system. $others" ;;
worker) agent=$WORKER brief=$CAMPAIGN_BRIEF work=$CAMPAIGN_TASK
    prompt="You are a worker of a campaign. Read the brief at $brief to its end and do exactly the task it describes. Work only inside the current directory, and never search the whole file system. Write the result file at $CAMPAIGN_RESULT when you are done, and end. $others" ;;
seat) agent="- $3 $4" brief=$PANEL_BRIEF work=$PANEL_SUBJECT
    prompt="You hold one seat of a panel. Read the brief at $brief to its end, read the sources it names, and write your vote as the JSON file $PANEL_VOTE. Change no other file. End when the vote is written." ;;
ticket) agent=$WORKER brief=$TICKET_BRIEF work="ticket $PLANNING_NODE"
    prompt="You build one ticket. Read $brief to its end. The current directory is a clone of the repository at the ticket's base, on the ticket's own branch. Follow the repository's own agent instructions, make the change with its tests, run the checks that the ticket names, and commit. Push nothing, open no pull request and write to nobody. Never search the whole file system. $others For each review or gate that the repository asks for ahead of a pull request, write one line to the file $TICKET_GATES: 'passed NAME' where it ran whole and passed, else 'blocked NAME: what it lacked'. Write the line 'none' where the repository asks for no gate. End when the work is committed and that file is written." ;;
fresh) agent=$WORKER brief=$3 work="fresh ${PANEL_SUBJECT:-${CAMPAIGN_TASK:-${PLANNING_ACTION:-} ${PLANNING_NODE:-}}}" tools=read,grep,find,ls
    prompt="Another agent asks you to read something with fresh eyes. Read the brief at $brief to its end and do what it asks. You can read and change nothing. Your last message is your report." ;;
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

# One run of the client. Its own retry is off, so that no stop of a provider is asked again. The variable
# is for the clients that the agent may start by itself.
client() {
    PI_CODING_AGENT_SESSION_DIR=$dir/strays "$CLIENT" --print --model "$PROVIDER/$model" --thinking "$level" --session-dir "$dir" \
        --no-extensions --no-skills --no-prompt-templates --no-mcp --no-approve --tools "$tools" "$@" </dev/null
}

# How the client says that the last reply of the records $@ ended. A session with no reply has no word.
last() {
    awk 1 /dev/null "$@" | jq -nRc '
      [inputs | fromjson? | select(.type == "message") | .message | select(.role == "assistant")] | last
      | {stop: (.stopReason // null), error: (.errorMessage // null)}'
}
own() { for record in "$dir"/*.jsonl; do [ ! -f "$record" ] || printf '%s\n' "$record"; done; }

# How many replies the session holds that are no error.
replies() {
    # shellcheck disable=SC2046 # No path of a job holds a blank.
    awk 1 /dev/null $(own) | jq -nR '
      [inputs | fromjson? | select(.type == "message") | .message | select(.role == "assistant" and .errorMessage == null)] | length'
}

stamp() { date -u -d "@$1" +%Y-%m-%dT%H:%M:%SZ; }
# The echo of some shells works out a backslash, and an error can hold one.
outage() { printf '%s %s: %s\n' "$(stamp "$(date +%s)")" "$(basename "$dir")" "$1" >>"$job/outages.log"; }

# A busy provider is no answer: the same session goes on behind a pause, up to four times. ENDED tells
# it from a stop, by the output of the session so far, and only its word `transient` goes on. A call that
# reached no model takes its word `other` and the client's own error, so a stop is never asked again. The output of
# each run is printed as the run ends, so that hold.sh finds it also where this script is killed in a pause.
tries=0 busy=0 since='' heard=0 without=0
set -- -- "$prompt"
while :; do
    code=0 begun=$(date +%s)
    client "$@" >"$dir/run.log" 2>&1 || code=$?
    # shellcheck disable=SC2046
    error=$(last $(own) | jq -r '.error // empty')
    [ -z "$error" ] || { [ "$code" -ne 0 ] || code=1; printf '\n%s\n' "$error" >>"$dir/run.log"; }
    tee -a "$dir/output.log" <"$dir/run.log"
    count=$(replies)
    if [ -n "$since" ] && [ "$count" -gt "$heard" ]; then
        outage "a model answers again; none was reached from $(stamp "$since") to $(stamp "$begun")"
        without=$((without + begun - since)) since=''
    fi
    heard=$count
    [ "$code" -ne 0 ] || break
    word=$("$ENDED" end --root "$job/holds" "$dir/output.log") || break
    if [ "$word" = transient ] && [ "$busy" -lt 4 ]; then
        busy=$((busy + 1)) pause=$busy cause='The provider was busy.'
    elif [ "$word" = other ] && [ -n "${NO_MODEL:-}" ] && printf '%s\n' "$error" | grep -Eq -- "$NO_MODEL"; then
        at=$(date +%s)
        [ -n "$since" ] || { since=$at lacked=0; outage "no model was reached: $error"; }
        if [ $((at - since)) -ge "$OUTAGE_SECONDS" ]; then
            code=69 without=$((without + at - since))
            said="no model was reached from $(stamp "$since") to $(stamp "$at"), so this session ends: $error"
            outage "$said"
            printf 'agent.sh: %s\n' "$said" | tee -a "$dir/output.log"
            break
        fi
        lacked=$((lacked + 1)) pause=$((lacked < 5 ? lacked : 5)) cause='No model was reached.'
    else
        break
    fi
    tries=$((tries + 1))
    sleep $((pause * ${PAUSE_SECONDS:-60}))
    set -- --continue -- "$cause Go on from where you stopped."
done
rm "$dir/run.log"

# A stop of a provider in a client that the agent started by itself is an answer to this work as well: its
# text goes to the end of the output, where hold.sh reads it.
# shellcheck disable=SC2044
for record in $(find "$dir/strays" -name '*.jsonl' -type f 2>/dev/null); do
    error=$(last "$record" | jq -r '.error // empty')
    [ -n "$error" ] || continue
    printf '\n%s\n' "$error" >"$dir/stray.log"
    word=$("$ENDED" end --root "$job/holds" "$dir/stray.log") || word=unread
    case $word in
    transient | other) ;;
    *)
        code=1
        { echo "agent.sh: a client that this session started by itself was ended by its provider"; cat "$dir/stray.log"; } | tee -a "$dir/output.log"
        break
        ;;
    esac
done

# The plan's log says why this session of a step added nothing else. Before the plan's root stands there is
# no node to name, and the log stays as it is.
if [ "$code" -eq 69 ] && [ "$role" = step ]; then
    node=${PLANNING_NODE:-$(jq -rn '[inputs | select(.type == "enrolled")][0].node // empty' "$job/repo/planning/events.jsonl" 2>/dev/null || true)}
    if [ -n "$node" ]; then
        jq -n --arg id "no-model-$(date -u +%Y%m%d-%H%M%S)-$$" --arg node "$node" --arg note "The session of \`$work\` ended with no answer of a model: $said" \
            '{id: $id, type: "refined", node: $node, session: "agent-start", note: $note, changes: {}}' >"$dir/outage.json"
        (cd "$job/repo" && $PLAN apply planning "$dir/outage.json") >"$dir/outage.log" 2>&1 || true
    fi
fi
# shellcheck disable=SC2046
jq -n --argjson last "$(last $(own))" --arg ended "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson status "$code" --argjson tries "$tries" \
    --argjson without "$without" '{ended: $ended, status: $status, waits: $tries, without_model: $without} + $last' >"$dir/end.json"
exit "$code"
