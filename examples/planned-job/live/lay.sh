#!/bin/sh
# The launcher of a live job: lays the directory JOB from a file of settings, and starts nothing.
#
#   lay.sh SETTINGS JOB
#
# JOB gets the two programs that ../README.md asks for, `driver` and `state`, with the request, the
# authority file, a clone of the repository at its commit, landing.git, by which ticket.sh reads what
# landed, and the directories in which the job keeps its records. JOB must not stand yet: a job has one
# request and one authority for its life.
# It refuses a call from inside a job, so that no agent of a job writes the authority of another. The names that go
# into each request of the runtime are held to its rule here, ahead of the job.
set -eu

fail() { echo "lay.sh: $1" >&2; exit 2; }
[ $# -eq 2 ] || fail 'usage: lay.sh SETTINGS JOB'
[ -z "${JOB_BOX:-}${PLANNING_SESSION:-}${CAMPAIGN_TASK:-}${PANEL_SEAT:-}" ] || fail 'an agent of a job lays no job'
here=$(cd "$(dirname "$0")" && pwd -P)
case $1 in /*) settings=$1 ;; *) settings=$PWD/$1 ;; esac
case $2 in /*) job=$2 ;; *) job=$PWD/$2 ;; esac
[ -f "$settings" ] || fail "no settings at $settings"
[ ! -e "$job" ] || fail "$job stands already; a new job takes a new directory"
# shellcheck disable=SC1090 # The settings are the caller's.
. "$settings"
# keep.sh asks under the name of the job's directory with a number behind it, and an id has 200 bytes at most.
named() {
    case $2 in '' | *[!A-Za-z0-9_-]*) fail "$1 is \"$2\", and the runtime takes ASCII letters, digits, - and _ alone" ;; esac
    [ ${#2} -le 190 ] || fail "$1 is longer than 190 bytes"
}
named "the name of the job's directory" "$(basename "$job")"
named OWNER "$OWNER"
named SUCCESSOR "$SUCCESSOR"
[ "$OWNER" != "$SUCCESSOR" ] || fail "OWNER and SUCCESSOR are both $OWNER, and a duty has two holders"
case $job in *[[:space:]\'\*\?\[]*) fail "$job holds a blank, a quote or a sign of a pattern, which the job's programs do not take" ;; esac
# shellcheck disable=SC2086 # NEEDS is a list of files.
for file in "$REQUEST" "$HOLD" "$ENDED" "$CLIENT" "$MODELS" ${NEEDS:-}; do
    [ -s "$file" ] || fail "$file is absent or empty"
done
awk -v l="$LIMIT_USD" -v r="$RESERVE_USD" 'BEGIN { exit !(l > r && r > 0) }' ||
    fail "LIMIT_USD $LIMIT_USD is not above RESERVE_USD $RESERVE_USD, or the reserve is not above 0"
for path in $WRITE; do
    [ ! -f "$path" ] || fail "WRITE names the file $path; a program that replaces it by a rename fails on it in the box, so name its directory"
done
[ "$OUTAGE_SECONDS" -lt "$STEP_SECONDS" ] || fail "OUTAGE_SECONDS $OUTAGE_SECONDS is not below STEP_SECONDS $STEP_SECONDS"

# shellcheck disable=SC2086 # Each value is a list of words.
family() { set -- $1; echo "$1"; }
# shellcheck disable=SC2086
model() { set -- $1; echo "$2"; }

# Each model needs a price, since a reply without one would count as free.
priced() {
    PI_CODING_AGENT_DIR=$1 "$CLIENT" --offline --list-models 2>&1 | awk -v m="$2" '$2 == m { found = 1 } END { exit !found }'
}

mkdir -p "$job"
job=$(cd "$job" && pwd -P)
mkdir "$job/holds" "$job/sessions" "$job/meter" "$job/home" "$job/tmp" "$job/kills" "$job/tickets" \
    "$job/client" "$job/runtime"
cp "$settings" "$job/settings"
cp "$REQUEST" "$job/request.md"
cp "$MODELS" "$job/client/models.json"
printf '%s\n' '{"retry": {"enabled": false, "provider": {"maxRetries": 0}}, "quietStartup": true}' \
    >"$job/client/settings.json"
for name in $(printf '%s\n%s\n' "$AGENT" "$WORKER" | awk '{ print $2 }') $(printf '%s\n' "$PANEL" | awk '{ print $3 }'); do
    priced "$job/client" "$name" || fail "the client at $CLIENT knows no model $name"
done

git clone -q "$REPOSITORY" "$job/repo"
git -C "$job/repo" checkout -q -B "$LANDS_ON" "$COMMIT"
[ "$(git -C "$job/repo" rev-parse HEAD)" = "$COMMIT" ] || fail "COMMIT is no full commit id: $COMMIT"
[ ! -e "$job/repo/planning" ] || fail 'the repository holds a directory planning already'
git -C "$job/repo" config user.name 'planned job'
git -C "$job/repo" config user.email 'planned-job@example.invalid'
git -C "$job/repo" config commit.gpgsign false
echo 'planning/' >>"$job/repo/.git/info/exclude"
git init -q --bare "$job/published.git"
git clone -q --bare --single-branch --branch "$LANDS_ON" "$REPOSITORY" "$job/landing.git"

printf '%s\n' "$PANEL" | jq -R -n --arg run "$here/agent.sh" --arg job "$job" --arg from "$LIMIT_FROM" \
    --argjson limit "$LIMIT_USD" --argjson auditors "$AUDITORS" --argjson rounds "$ROUNDS" \
    --argjson seconds "$SEAT_SECONDS" '
  {contract: "authority/1", mode: "unattended", set_by: ("operator:" + $from),
   panel: {auditors: $auditors, rounds: $rounds, seat_seconds: $seconds,
     seats: [inputs | split(" ") | select(length == 4)
       | {id: .[0], family: .[1], model: .[2], command: ["sh", $run, $job, "seat", .[2], .[3]]}]},
   limits: {spend_usd: $limit},
   allowed: {stores: [], exports: [{remote: ($job + "/published.git"), branch: "campaign/*"}]}}' \
    >"$job/authority.json"
outside=$(jq --arg own "$(family "$AGENT")" '[.panel.seats[] | select(.family != $own)] | length' "$job/authority.json")
families=$(jq --arg own "$(family "$AGENT")" '[.panel.seats[].family | select(. != $own)] | unique | length' "$job/authority.json")
[ "$outside" -gt "$AUDITORS" ] && [ "$families" -ge 2 ] ||
    fail "the panel seats $outside outside the family $(family "$AGENT"), of $families families; it takes $AUDITORS votes and an arbiter, of two families"

# The panel's votes come from its first AUDITORS seats outside AGENT's family, and the next seat settles a split.
voting=$(jq -r --arg own "$(family "$AGENT")" --argjson votes "$AUDITORS" '[.panel.seats[] | select(.family != $own)]
    | .[0:$votes] | map(.family) | unique | if length < 2 then join(" ") else empty end' "$job/authority.json")
[ -z "$voting" ] || fail "each of the first $AUDITORS seats, which vote, is of the family $voting: seat a second family among them"
shared=$(jq -r --arg own "$(family "$AGENT")" --argjson votes "$AUDITORS" '[.panel.seats[] | select(.family != $own)]
    | .[$votes] as $last | .[0:$votes] | map(select(.family == $last.family)) | if . == [] then empty else "\($last.id) is of the family \($last.family)" end' "$job/authority.json")
[ -z "$shared" ] || [ -n "${ARBITER_SHARES:-}" ] ||
    fail "the arbiter $shared, which votes already: seat a third family there, or say in ARBITER_SHARES why the host has none"

cat >"$job/driver" <<PROGRAM
#!/bin/sh
# Runs the plan to its end, as lay.sh wrote it. It holds the descriptor 9 of its starter. Each start
# leaves a line in driver.starts: the time, the bytes of the plan's log, the process and its start.
cd '$job/repo'
echo "\$(date -u +%Y-%m-%dT%H:%M:%SZ) \$(cat planning/events.jsonl 2>/dev/null | wc -c) \$\$ \$(sed 's/.*) //' /proc/\$\$/stat | cut -d' ' -f20)" >>'$job/driver.starts'
exec env -i HOME='$job/home' PATH='$AGENT_PATH' TMPDIR='$job/tmp' $AGENT_ENV \\
    $DRIVE planning --request '$job/request.md' --authority '$job/authority.json' \\
    --agent "sh '$here/agent.sh' '$job' step" --as '$(family "$AGENT"),$(model "$AGENT")' \\
    --worker "sh '$here/agent.sh' '$job' worker" --spent "sh '$here/spent.sh' '$job'" \\
    --step-seconds '$STEP_SECONDS'
PROGRAM
cat >"$job/state" <<PROGRAM
#!/bin/sh
# The plan's next step, as lay.sh wrote it. No work is left that an agent can do where the spend
# reached its limit or cannot be read, where the provider ended a session of the plan, and where three
# drivers in a row added nothing to the plan's log: a fourth would only repeat what failed.
cd '$job/repo'
stopped() { printf '{"action": "stopped", "node": null, "why": "%s"}\n' "\$1"; exit 0; }
spent=\$(sh '$here/spent.sh' '$job') || stopped 'the spend cannot be read'
awk -v s="\$spent" -v l='$LIMIT_USD' 'BEGIN { exit !(s < l) }' || stopped 'the spend reached the limit'
[ ! -e planning/.drive/held.json ] || stopped 'the provider ended a session of the plan'
size=\$(cat planning/events.jsonl 2>/dev/null | wc -c)
idle=\$(tail -n 3 '$job/driver.starts' 2>/dev/null | awk -v s="\$size" '\$2 == s { n++ } END { print n + 0 }')
[ "\$idle" -lt 3 ] || stopped 'three drivers in a row added nothing to the plan'
[ -s planning/events.jsonl ] || { echo '{"action": "size", "node": null, "why": "the plan holds no node"}'; exit 0; }
exec $PLAN next planning
PROGRAM
chmod 755 "$job/driver" "$job/state"
echo "laid $job: $(git -C "$job/repo" log -1 --format=%H), limit $LIMIT_USD USD, $outside seats outside $(family "$AGENT")"
