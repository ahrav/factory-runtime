#!/bin/sh
# Carries each ticket of a live job's plan from its release to its result.
#
#   ticket.sh JOB
#
# A piece that the plan released as a ticket is built outside the driver. For each such piece that
# waits for its result, one call does the next thing that is left, in the directory
# tickets/<n>-<revision of the release>:
#
# 1. It starts one session of agent.sh on the ticket's text, in a clone at the plan's base, on the
#    branch campaign/ticket-<n>-<revision>, and lays the committed branch into JOB/published.git. The
#    branch goes on to the code host by the operator, since the job's agents hold no credential of
#    it. The file `ready` names its head, and pull-request.md holds the session's report. The session states
#    in the file `gates` how each review ended that the repository asks for. One that it left blocked, or no
#    statement at all, stands in `blocked`, ahead of the report, and in the note of the result.
# 2. Once the branch LANDS_ON of the repository holds that head, it runs LANDED_CHECK, and the check
#    of each row of the plan's scope that names the piece, in a clean clone at the landed commit: the one by
#    which that branch's own line first held the head, so the merge where it came by one. It
#    then writes the plan's `result` event with the revision of the release, through the plan's own
#    program, which refuses one of an older revision. A row's check can be a procedure in words, and the plan
#    does not say which. Where its text is no command, nothing runs and the row stays open in the plan, with its
#    name in the note: the result neither credits it nor fails by it. A check that ran counts by its status,
#    whichever that is. Each row has its output in a file of its own, whose first line names the row. Where a scope
#    of the plan does not read, no result is written until it does.
# 3. Where LANDING_SECONDS pass behind `ready` with no landing, it records a stop of the piece in the
#    plan. The rest of the plan goes on, and a later landing takes a `refined` event of the piece.
#
# All of this runs in the box of box.sh, since the checks, the hooks of the clones and the files that they
# write are an agent's. Ahead of it, outside, it reads LANDS_ON into JOB/landing.git, which no agent can write.
#
# It ends a session at STEP_SECONDS, and where the spend reached the limit or cannot be read, since the
# driver watches the plan's own steps alone.
#
# A head that lands by a squash reads as not landed: the file `landed` beside `ready` can then name
# the commit by hand. A failed check returns a failed result, and so does a second session that
# leaves nothing committed: the piece then comes back to the plan. A session that its provider ended
# is recorded as a stop of the piece, and so is one that had no credentials for OUTAGE_SECONDS.
set -eu
here=$(cd "$(dirname "$0")" && pwd -P)
job=$(cd "$1" && pwd -P)
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
planning=$job/repo/planning
now() { date -u +%Y-%m-%dT%H:%M:%SZ; }
# The echo of some shells works out a backslash, and these lines hold the words of others.
say() { printf '%s %s\n' "$(now)" "$1"; }
if [ -z "${JOB_BOX:-}" ]; then
    # A session can run for hours between this reading and the look at a landing's time.
    LANDS_READ=$(date +%s)
    export LANDS_READ
    git --git-dir="$job/landing.git" fetch -q "$REPOSITORY" "+refs/heads/$LANDS_ON:refs/heads/$LANDS_ON" || {
        say "$LANDS_ON of the repository could not be read, so the tickets wait for the next call"
        exit 0
    }
    code=0
    sh "$here/box.sh" "$job" sh "$here/ticket.sh" "$job" || code=$?
    exit "$code"
fi
apply() { (cd "$job/repo" && $PLAN apply planning "$dir/result.json") >"$dir/apply.log" 2>&1; }

# Records how the ticket $2 of the piece $1 ended short of a landing: the event is $4 with the fields $5.
unlanded() {
    jq -n --arg id "ticket-$2-r$3-$4" --arg node "$1" --arg type "$4" --argjson fields "$5" \
        '{id: $id, type: $type, node: $node, session: "ticket-return"} + $fields' >"$dir/result.json"
    if apply; then now >"$dir/returned"; fi
    say "ticket $2: recorded as $4: $(tail -n 1 "$dir/apply.log")"
}

# Whether the spend with its reserve is a known amount below the limit.
affordable() {
    spent=$(sh "$here/spent.sh" "$job" 2>/dev/null) && awk -v s="$spent" -v l="$LIMIT_USD" 'BEGIN { exit !(s < l) }'
}

# Runs a command in a process group of its own with its output in build.log, and prints its status: 124
# where this function ended it. A command that ended by itself, also during the last look, keeps its own.
watched() {
    setsid "$@" >"$dir/build.log" 2>&1 </dev/null &
    session=$! over='' begun=$(date +%s)
    read_at=$begun
    while kill -0 "$session" 2>/dev/null; do
        sleep "${LOOK_SECONDS:-5}"
        at=$(date +%s)
        [ $((at - begun)) -lt "$STEP_SECONDS" ] || over="it passed its limit of $STEP_SECONDS seconds"
        if [ $((at - read_at)) -ge "${SPENT_SECONDS:-300}" ]; then
            read_at=$at
            affordable || over='the spend reached the limit or cannot be read'
        fi
        [ -n "$over" ] || continue
        kill -0 "$session" 2>/dev/null || { over=''; break; }
        # `kill -TERM -- -N` is no signal to a group in every shell; `kill -s TERM -- -N` is.
        kill -s TERM -- "-$session" 2>>"$dir/build.log" || true
        sleep "${GRACE_SECONDS:-10}"
        ! kill -0 "-$session" 2>/dev/null || kill -s KILL -- "-$session" 2>>"$dir/build.log" || true
        break
    done
    code=0
    wait "$session" || code=$?
    [ -z "$over" ] || { echo "ticket.sh: the session was ended: $over" >>"$dir/build.log"; code=124; }
    echo "$code"
}

# Builds the ticket $2 of the piece $1 by one session, from the text $3, released at the revision $4.
build() {
    mkdir -p "$dir"
    [ -d "$dir/repo" ] || {
        git clone -q "$job/repo" "$dir/repo"
        git -C "$dir/repo" remote set-url origin "$job/landing.git"
        git -C "$dir/repo" fetch -q origin "+refs/heads/$LANDS_ON:refs/remotes/origin/$LANDS_ON"
        git -C "$dir/repo" checkout -q -b "campaign/ticket-$2-$4" "$COMMIT"
        git -C "$dir/repo" config user.name 'planned job'
        git -C "$dir/repo" config user.email 'planned-job@example.invalid'
        git -C "$dir/repo" config commit.gpgsign false
    }
    cp "$planning/$3" "$dir/ticket.md"
    rm -f "$dir/gates" "$dir/blocked"
    # shellcheck disable=SC2086 # AGENT_ENV is a list of assignments.
    code=$(cd "$dir/repo" && watched env -i HOME="$job/home" PATH="$AGENT_PATH" TMPDIR="$job/tmp" $AGENT_ENV JOB_BOX="$JOB_BOX" \
        PLANNING_ACTION=ticket PLANNING_NODE="$1" TICKET_BRIEF="$dir/ticket.md" TICKET_GATES="$dir/gates" \
        sh "$here/box.sh" "$job" sh "$here/agent.sh" "$job" ticket)
    head=$(git -C "$dir/repo" rev-parse "campaign/ticket-$2-$4")
    if [ "$code" -eq 77 ]; then
        fields=$(jq -n --arg reason "$(tail -n 1 "$dir/build.log")" '{reason: $reason, needs: "Change the work, and remove its hold."}')
        unlanded "$1" "$2" "$4" stopped "$fields"
        return
    fi
    if [ "$code" -eq 69 ]; then
        fields=$(jq -n --arg reason "$(tail -n 1 "$dir/build.log")" \
            '{reason: $reason, needs: "Let the host reach its models again, and set the piece again with a refined event."}')
        unlanded "$1" "$2" "$4" stopped "$fields"
        return
    fi
    if [ "$code" -ne 0 ] || [ "$head" = "$COMMIT" ]; then
        say "ticket $2: its session ended at status $code with the head $head" | tee -a "$dir/failed"
        [ "$(wc -l <"$dir/failed")" -ge 2 ] || return 0
        fields=$(jq -n --argjson revision "$4" '{passed: false, revision: $revision, note: "Two sessions left the ticket unbuilt."}')
        unlanded "$1" "$2" "$4" result "$fields"
        return
    fi
    git -C "$dir/repo" push -q "$job/published.git" "campaign/ticket-$2-$4"
    if [ -s "$dir/gates" ]; then
        grep -v -e '^passed ' -e '^none$' -e '^[[:space:]]*$' "$dir/gates" >"$dir/blocked" || true
    else
        echo 'blocked: the session stated no result of a review gate' >"$dir/blocked"
    fi
    {
        [ ! -s "$dir/blocked" ] || { printf '## Review gates that did not pass\n\n'; sed 's/^/- /' "$dir/blocked"; echo; }
        cat "$dir/build.log"
    } >"$dir/pull-request.md"
    date -u -d "+$LANDING_SECONDS seconds" +%Y-%m-%dT%H:%M:%SZ >"$dir/land-by"
    echo "$head" >"$dir/ready"
    gates=
    [ ! -s "$dir/blocked" ] || gates=", with a review gate that did not pass ($(paste -sd';' "$dir/blocked"))"
    say "ticket $2: built at $head$gates and laid into published.git as campaign/ticket-$2-$4; it lands on $LANDS_ON by $(cat "$dir/land-by"), or its piece stops"
}

# Whether its first argument is a command, and starts nothing: the shell can read it, and its first word is a
# path, a program, a word of the shell, or has a sign that the shell works out.
COMMAND='sh -n -c "$1" || exit 1
word=$(printf "%s\n" "$1" | awk "NF { print \$1; exit }")
if printf "%s\n" "$word" | grep -q "^[A-Za-z0-9_.-]*[,.:;]*$" && ! command -v -- "$word" >/dev/null; then
    printf "no command: %s\n" "$1"
    exit 1
fi'

# Runs the words of a shell $2 on the text $3 at the landed commit, with its output at the end of $1.
at_landed() {
    # shellcheck disable=SC2086
    (cd "$dir/landed-tree" && env -i HOME="$job/home" PATH="$AGENT_PATH" TMPDIR="$job/tmp" $AGENT_ENV JOB_BOX="$JOB_BOX" \
        sh -c "$2" sh "$3") >>"$planning/$1" 2>&1 </dev/null
}

# Runs the check $2 at the landed commit, with its output at the end of $1. Prints the status with which it ended,
# whichever that is, or `open` where its text is no command and nothing ran.
check() {
    code=0
    if at_landed "$1" "$COMMAND" "$2"; then
        # shellcheck disable=SC2016
        at_landed "$1" 'exec sh -c "$1"' "$2" || code=$?
    else
        code=open
    fi
    echo "$code"
}

# The rows of the plan's scopes that name the piece $1 or its ticket $2, each with the check of its bar. The bar is
# the one of the row's own obligation, since two obligations can name theirs alike. It fails where a scope does not
# read or a row names no bar of it: what the landing owes is then unknown.
owed() {
    for scope in "$planning"/scope/*.json; do
        jq -nc --arg node "$1" --arg ticket "#$2" '[inputs] | if length == 1 then .[0] else error("it holds no one scope") end
            | . as $s | .closure[] | select(.work_item == $node or .work_item == $ticket)
            | . as $row | ($s.disciplines | getpath($row.obligation | split("."))) as $entry
            | if $entry.bar.id? != $row.bar or (($entry.bar.check? | type) != "string" and $entry.bar.kind? != "reviewed-artifact")
              then error("the row of \($row.bar) names no bar with a check") else . end
            | select($entry.bar.kind != "reviewed-artifact")
            | {scope: $s.node, obligation: .obligation, bar: .bar, target: .target, revision: $entry.revision, command: $entry.bar.check}' "$scope" || {
            say "ticket $2: $scope does not read" >&2
            return 1
        }
    done
}

# Returns the ticket $2 of the piece $1 to the plan where its head has landed.
give_back() {
    head=$(cat "$dir/ready")
    git -C "$dir/repo" fetch -q origin "+refs/heads/$LANDS_ON:refs/remotes/origin/$LANDS_ON"
    if [ ! -s "$dir/landed" ]; then
        if ! git -C "$dir/repo" merge-base --is-ancestor "$head" "origin/$LANDS_ON"; then
            [ "$LANDS_READ" -ge "$(date -d "$(cat "$dir/land-by")" +%s)" ] || return 0
            fields=$(jq -n --arg reason "campaign/ticket-$2-$4 at $head did not land on $LANDS_ON by $(cat "$dir/land-by")." \
                --arg needs "Land that head, set the piece again with a refined event, and start the clock again." \
                '{reason: $reason, needs: $needs}')
            unlanded "$1" "$2" "$4" stopped "$fields"
            return
        fi
        # The commit of LANDS_ON's own line that brought the head in: the oldest one there that is the head
        # or stands above it.
        { echo "$head"; git -C "$dir/repo" rev-list --ancestry-path "$head..origin/$LANDS_ON"; } >"$dir/above"
        git -C "$dir/repo" rev-list --first-parent "origin/$LANDS_ON" | grep -Fxf "$dir/above" | tail -n 1 >"$dir/landed"
    fi
    landed=$(cat "$dir/landed")
    owed "$1" "$2" >"$dir/rows.jsonl" || {
        say "ticket $2: landed at $landed, and its result waits, since the plan does not say what it owes"
        return 0
    }
    rm -rf "$dir/landed-tree"
    git clone -q "$dir/repo" "$dir/landed-tree"
    git -C "$dir/landed-tree" fetch -q "$dir/repo" "refs/remotes/origin/$LANDS_ON"
    git -C "$dir/landed-tree" checkout -q --detach "$landed"
    git -C "$job/repo" fetch -q "$dir/repo" "refs/remotes/origin/$LANDS_ON:refs/remotes/origin/$LANDS_ON"
    evidence=evidence/ticket-$2-$4
    mkdir -p "$planning/$evidence"
    passed=true
    : >"$planning/$evidence/landed-check.log"
    code=$(check "$evidence/landed-check.log" "$LANDED_CHECK")
    [ "$code" = 0 ] || passed=false
    : >"$dir/evidence.jsonl"
    n=0
    while IFS= read -r row; do
        # Two rows can name their bars alike, and a bar's name can hold a `/`. The plan takes two outputs of the
        # same bytes for one run, so each begins with its row.
        n=$((n + 1))
        log=$evidence/$n-$(printf '%s' "$row" | jq -r .bar | tr -c 'A-Za-z0-9_.\n-' - | head -n 1 | cut -c1-80).log
        printf '%s' "$row" | jq -r --arg n "$n" '"row \($n), \(.obligation) of \(.scope): \(.command)"' >"$planning/$log"
        code=$(check "$log" "$(printf '%s' "$row" | jq -r .command)")
        printf '%s' "$row" | jq -c --arg commit "$landed" --arg code "$code" --arg output "$log" \
            --arg digest "sha256:$(sha256sum "$planning/$log" | cut -d' ' -f1)" \
            '. + {commit: $commit, outcome: ({"0": "passed", "open": "open"}[$code] // "failed"),
              exit: ($code | tonumber? // null), output: $output, output_digest: $digest}' >>"$dir/evidence.jsonl"
    done <"$dir/rows.jsonl"
    ! grep -q '"outcome":"failed"' "$dir/evidence.jsonl" || passed=false
    left=$(jq -sr '[.[] | select(.outcome == "open") | .bar] | if . == [] then "" else " Open, since its check is no command: " + join(", ") + "." end' "$dir/evidence.jsonl")
    [ ! -s "$dir/blocked" ] || left="$left A review gate did not pass at the build: $(paste -sd';' "$dir/blocked")."
    lines=$(git -C "$dir/repo" diff --numstat "$(git -C "$dir/repo" merge-base "$COMMIT" "$head")" "$head" -- . ':(exclude,glob)**/tests/**' ':(exclude)*.md' |
        awk '{ n += $1 + $2 } END { print n + 0 }')
    jq -s --arg id "ticket-$2-landed-$(git -C "$dir/repo" rev-parse --short=12 "$landed")" --arg node "$1" --arg commit "$landed" \
        --argjson passed "$passed" --argjson revision "$4" --argjson lines "$lines" --arg base "$LANDS_ON" \
        --arg note "ticket.sh read the head $head on $LANDS_ON at $landed. Its check there is $evidence/landed-check.log: $LANDED_CHECK.$left" \
        '{id: $id, type: "result", node: $node, session: "ticket-return", passed: $passed, revision: $revision, commit: $commit, note: $note,
          landing: {lines: $lines, scope: "added and removed lines, tests and Markdown left out", base: $base},
          evidence: map(select(.outcome != "open"))}' \
        "$dir/evidence.jsonl" >"$dir/result.json"
    if apply; then
        now >"$dir/returned"
        say "ticket $2: landed at $landed and returned to the plan, passed $passed.$left"
    else
        say "ticket $2: landed at $landed, and the plan refused its result: $(tail -n 1 "$dir/apply.log")"
    fi
}

for slice in "$planning"/slices/*.json; do
    [ -f "$slice" ] && [ "$(jq -r '.sent.kind // empty' "$slice")" = ticket ] || continue
    node=$(basename "$slice" .json)
    [ "$(jq -r .state "$planning/nodes/$node.json")" = released ] || continue
    ref=$(jq -r .sent.ref "$slice")
    number=$(basename "$ref" .md)
    revision=$(jq -r .revision "$slice")
    dir=$job/tickets/$number-$revision
    if [ -s "$dir/ready" ]; then
        give_back "$node" "$number" "$ref" "$revision"
    else
        build "$node" "$number" "$ref" "$revision"
    fi
done
