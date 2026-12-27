#!/usr/bin/env bash
# Merges a pull request into main where every check on its exact head is green at this moment.
#
#     .github/merge.sh NUMBER
#
# The repository has no branch protection, so this command is what holds back a red head and an
# unfinished one. It reads the head's commit once, asks for every check run and every commit status
# of that commit, and hands the same commit to the merge, which the code host refuses where the
# head has moved. The job `checks` of .github/workflows/checks.yml must have passed there. It
# refuses while a review thread is open or the threads do not read whole. Behind the merge it reads
# the same commit once more and reports that read on the pull request.
#
# A failure stands against its head, also where a later run of the same check passed. The rules are
# those of docs/decisions/436-how-a-change-lands.md.
set -euo pipefail
repo=ahrav/factory-runtime
refuse() {
    echo "merge.sh: $*" >&2
    exit 1
}
number=${1:?usage: merge.sh NUMBER}

# What keeps the commit $1 from being green, on one line, and nothing where it is green. Each answer
# is a list of pages. The count that the host names with the runs tells whether all were read.
red() {
    local runs statuses said
    local at=repos/$repo/commits/$1
    if ! runs=$(gh api --paginate --slurp "$at/check-runs?filter=all&per_page=100") ||
        ! statuses=$(gh api --paginate --slurp "$at/statuses?per_page=100"); then
        echo "the list of checks was not read"
        return
    fi
    said=$(jq -rn --slurpfile runs <(echo "$runs") --slurpfile statuses <(echo "$statuses") '
        ($runs | first) as $runs | ($statuses | first) as $statuses |
        def whole(list): length > 0 and .[0].total_count == (map(list | length) | add);
        def failed: IN("failure", "timed_out", "startup_failure", "action_required");
        [$runs[].check_runs[]] as $all |
        ($all | group_by([.app.id, .name]) | map(max_by(.id))) as $last |
        [$statuses[][]] as $told |
        if ($runs | whole(.check_runs)) and ($statuses | length > 0) | not
        then "the list of checks was not read whole" else empty end,
        ($all[] | select(.conclusion | failed) | "\(.name) ended with \(.conclusion)"),
        ($all[] | select(.status != "completed") | "\(.name) is \(.status)"),
        ($last[] | select(.status == "completed") |
            select(.conclusion | failed or IN("success", "neutral", "skipped") | not) |
            "\(.name) ended with \(.conclusion)"),
        ($told[] | select(.state | IN("failure", "error")) |
            "the status \(.context) was \(.state)"),
        ($told | group_by(.context) | map(max_by(.id))[] | select(.state == "pending") |
            "the status \(.context) is pending"),
        if any($last[]; .name == "checks" and .app.slug == "github-actions" and
            .conclusion == "success")
        then empty else "no run of checks has passed" end') || {
        echo "the list of checks does not read"
        return
    }
    echo "${said//$'\n'/, }"
}

# The count of open review threads. It fails where the pages do not hold as many threads as the host counts.
open_threads() {
    gh api graphql --paginate --slurp -F "number=$number" -F "owner=${repo%/*}" -F "name=${repo#*/}" -f query='
        query($owner: String!, $name: String!, $number: Int!, $endCursor: String) {
          repository(owner: $owner, name: $name) { pullRequest(number: $number) {
            reviewThreads(first: 100, after: $endCursor) {
              totalCount pageInfo { hasNextPage endCursor } nodes { isResolved } } } } }' |
        jq -er '[.[].data.repository.pullRequest.reviewThreads] |
            if length > 0 and .[0].totalCount == (map(.nodes | length) | add)
            then [.[].nodes[] | select(.isResolved != true)] | length else error("short") end'
}

pull=$(gh pr view "$number" -R "$repo" --json headRefOid,state,isDraft,baseRefName)
head=$(jq -r .headRefOid <<<"$pull")
[[ $head =~ ^[0-9a-f]{40}$ ]] || refuse "the pull request $number shows no head"
jq -e '.state == "OPEN" and .isDraft == false and .baseRefName == "main"' <<<"$pull" >/dev/null ||
    refuse "$number is no open pull request on main that is ready: $pull"
why=$(red "$head")
[ -z "$why" ] || refuse "$head is not green: $why"
open=$(open_threads) || refuse "the review threads of $number were not read whole"
[ "$open" = 0 ] || refuse "$number has $open open review threads"
gh pr merge "$number" -R "$repo" --merge --match-head-commit "$head"
echo "merge.sh: merged $number at $head"

why=$(red "$head")
if [ -z "$why" ]; then
    said="Behind the merge, every check on $head was read once more and is green."
else
    said="Behind the merge, $head was read once more and is not green: $why."
fi
gh pr comment "$number" -R "$repo" --body "$said"
[ -z "$why" ] || refuse "$said"
