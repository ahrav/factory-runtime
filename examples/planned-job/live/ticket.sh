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
#    it. The file `ready` names its head.
# 2. Once the branch LANDS_ON of the repository holds that head, it runs LANDED_CHECK, and the check
#    of each row of the plan's scope that names the piece, in a clean clone at the landed commit. It
#    then writes the plan's `result` event with the revision of the release, through the plan's own
#    program, which refuses one of an older revision.
# 3. Where LANDING_SECONDS pass behind `ready` with no landing, it records a stop of the piece in the
#    plan. The rest of the plan goes on, and a later landing takes a `refined` event of the piece.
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
apply() { (cd "$job/repo" && $PLAN apply planning "$dir/result.json") >"$dir/apply.log" 2>&1; }

# Records how the ticket $2 of the piece $1 ended short of a landing: the event is $4 with the fields $5.
unlanded() {
    jq -n --arg id "ticket-$2-r$3-$4" --arg node "$1" --arg type "$4" --argjson fields "$5" \
        '{id: $id, type: $type, node: $node, session: "ticket-return"} + $fields' >"$dir/result.json"
    if apply; then now >"$dir/returned"; fi
    echo "$(now) ticket $2: recorded as $4: $(tail -n 1 "$dir/apply.log")"
}

# Whether the spend with its reserve is a known amount below the limit.
affordable() {
    spent=$(sh "$here/spent.sh" "$job" 2>/dev/null) && awk -v s="$spent" -v l="$LIMIT_USD" 'BEGIN { exit !(s < l) }'
}

# Runs a command in a process group of its own with its output in build.log, and prints its status: 124
# where this function ended it.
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
        kill -TERM -- "-$session" 2>/dev/null || true
        sleep "${GRACE_SECONDS:-10}"
        kill -KILL -- "-$session" 2>/dev/null || true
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
        git -C "$dir/repo" remote set-url origin "$REPOSITORY"
        git -C "$dir/repo" fetch -q origin "+refs/heads/$LANDS_ON:refs/remotes/origin/$LANDS_ON"
        git -C "$dir/repo" checkout -q -b "campaign/ticket-$2-$4" "$COMMIT"
        git -C "$dir/repo" config user.name 'planned job'
        git -C "$dir/repo" config user.email 'planned-job@example.invalid'
        git -C "$dir/repo" config commit.gpgsign false
    }
    cp "$planning/$3" "$dir/ticket.md"
    # shellcheck disable=SC2086 # AGENT_ENV is a list of assignments.
    code=$(cd "$dir/repo" && watched env -i HOME="$job/home" PATH="$AGENT_PATH" TMPDIR="$job/tmp" $AGENT_ENV PLANNING_ACTION=ticket \
        PLANNING_NODE="$1" TICKET_BRIEF="$dir/ticket.md" sh "$here/agent.sh" "$job" ticket)
    head=$(git -C "$dir/repo" rev-parse "campaign/ticket-$2-$4")
    if [ "$code" -eq 77 ]; then
        fields=$(jq -n --arg reason "$(tail -n 1 "$dir/build.log")" '{reason: $reason, needs: "Change the work, and remove its hold."}')
        unlanded "$1" "$2" "$4" stopped "$fields"
        return
    fi
    if [ "$code" -eq 69 ]; then
        fields=$(jq -n --arg reason "$(tail -n 1 "$dir/build.log")" \
            '{reason: $reason, needs: "Give the host its credentials again, and set the piece again with a refined event."}')
        unlanded "$1" "$2" "$4" stopped "$fields"
        return
    fi
    if [ "$code" -ne 0 ] || [ "$head" = "$COMMIT" ]; then
        echo "$(now) ticket $2: its session ended at status $code with the head $head" | tee -a "$dir/failed"
        [ "$(wc -l <"$dir/failed")" -ge 2 ] || return 0
        fields=$(jq -n --argjson revision "$4" '{passed: false, revision: $revision, note: "Two sessions left the ticket unbuilt."}')
        unlanded "$1" "$2" "$4" result "$fields"
        return
    fi
    git -C "$dir/repo" push -q "$job/published.git" "campaign/ticket-$2-$4"
    echo "$head" >"$dir/ready"
    date -u -d "+$LANDING_SECONDS seconds" +%Y-%m-%dT%H:%M:%SZ >"$dir/land-by"
    echo "$(now) ticket $2: built at $head and laid into published.git as campaign/ticket-$2-$4; it lands on $LANDS_ON by $(cat "$dir/land-by"), or its piece stops"
}

# Runs the check $2 at the landed commit and keeps its output as $1. Prints its status.
check() {
    code=0
    # shellcheck disable=SC2086
    (cd "$dir/landed-tree" && env -i HOME="$job/home" PATH="$AGENT_PATH" TMPDIR="$job/tmp" $AGENT_ENV sh -c "$2") \
        >"$planning/$1" 2>&1 </dev/null || code=$?
    echo "$code"
}

# Returns the ticket $2 of the piece $1 to the plan where its head has landed.
give_back() {
    head=$(cat "$dir/ready")
    git -C "$dir/repo" fetch -q origin "+refs/heads/$LANDS_ON:refs/remotes/origin/$LANDS_ON"
    if [ ! -s "$dir/landed" ]; then
        if ! git -C "$dir/repo" merge-base --is-ancestor "$head" "origin/$LANDS_ON"; then
            [ "$(date +%s)" -ge "$(date -d "$(cat "$dir/land-by")" +%s)" ] || return 0
            fields=$(jq -n --arg reason "campaign/ticket-$2-$4 at $head did not land on $LANDS_ON by $(cat "$dir/land-by")." \
                --arg needs "Land that head, set the piece again with a refined event, and start the clock again." \
                '{reason: $reason, needs: $needs}')
            unlanded "$1" "$2" "$4" stopped "$fields"
            return
        fi
        # The commit of LANDS_ON's own line that brought the head in.
        git -C "$dir/repo" rev-list --first-parent --ancestry-path "$head..origin/$LANDS_ON" | tail -n 1 >"$dir/landed"
        [ -s "$dir/landed" ] || echo "$head" >"$dir/landed"
    fi
    landed=$(cat "$dir/landed")
    rm -rf "$dir/landed-tree"
    git clone -q "$dir/repo" "$dir/landed-tree"
    git -C "$dir/landed-tree" fetch -q "$dir/repo" "refs/remotes/origin/$LANDS_ON"
    git -C "$dir/landed-tree" checkout -q --detach "$landed"
    git -C "$job/repo" fetch -q "$dir/repo" "refs/remotes/origin/$LANDS_ON:refs/remotes/origin/$LANDS_ON"
    evidence=evidence/ticket-$2-$4
    mkdir -p "$planning/$evidence"
    passed=true
    code=$(check "$evidence/landed-check.log" "$LANDED_CHECK")
    [ "$code" -eq 0 ] || passed=false
    : >"$dir/evidence.jsonl"
    for scope in "$planning"/scope/*.json; do
        jq -c --arg node "$1" --arg ticket "#$2" '. as $s | .closure[] | select(.work_item == $node or .work_item == $ticket)
            | . as $row | ($s.disciplines | [.. | objects | select(.bar?.id? == $row.bar)] | first) as $entry
            | select($entry.bar.kind != "reviewed-artifact")
            | {scope: $s.node, obligation: .obligation, bar: .bar, target: .target, revision: $entry.revision, command: $entry.bar.check}' "$scope"
    done | while IFS= read -r row; do
        log=$evidence/$(printf '%s' "$row" | jq -r .bar).log
        code=$(check "$log" "$(printf '%s' "$row" | jq -r .command)")
        printf '%s' "$row" | jq -c --arg commit "$landed" --argjson code "$code" --arg output "$log" \
            --arg digest "sha256:$(sha256sum "$planning/$log" | cut -d' ' -f1)" \
            '. + {commit: $commit, outcome: (if $code == 0 then "passed" else "failed" end), exit: $code, output: $output, output_digest: $digest}' \
            >>"$dir/evidence.jsonl"
    done
    ! grep -q '"outcome":"failed"' "$dir/evidence.jsonl" || passed=false
    lines=$(git -C "$dir/repo" diff --numstat "$(git -C "$dir/repo" merge-base "$COMMIT" "$head")" "$head" -- . ':(exclude,glob)**/tests/**' ':(exclude)*.md' |
        awk '{ n += $1 + $2 } END { print n + 0 }')
    jq -s --arg id "ticket-$2-landed-$(git -C "$dir/repo" rev-parse --short=12 "$landed")" --arg node "$1" --arg commit "$landed" \
        --argjson passed "$passed" --argjson revision "$4" --argjson lines "$lines" --arg base "$LANDS_ON" \
        --arg note "ticket.sh read the head $head on $LANDS_ON at $landed. Its check there is $evidence/landed-check.log: $LANDED_CHECK" \
        '{id: $id, type: "result", node: $node, session: "ticket-return", passed: $passed, revision: $revision, commit: $commit, note: $note,
          landing: {lines: $lines, scope: "added and removed lines, tests and Markdown left out", base: $base}, evidence: .}' \
        "$dir/evidence.jsonl" >"$dir/result.json"
    if apply; then
        now >"$dir/returned"
        echo "$(now) ticket $2: landed at $landed and returned to the plan, passed $passed"
    else
        echo "$(now) ticket $2: landed at $landed, and the plan refused its result: $(tail -n 1 "$dir/apply.log")"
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
