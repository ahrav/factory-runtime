#!/usr/bin/env bash
# Merges a pull request into main where every check on its exact head is green at this moment.
#
#     .github/merge.sh NUMBER
#
# The repository has no branch protection, so this command is what holds back a red head and an
# unfinished one. It reads the head's commit once, asks for every check run and every commit status
# of that commit, and hands the same commit to the merge, which the code host refuses where the
# head has moved. The job `checks` of .github/workflows/checks.yml must have passed there. Behind
# the merge it reads the same commit once more and reports that read on the pull request.
#
# A failure stands against its head, also where a later run of the same check passed. The rules are
# those of docs/DECISIONS.md, "Every condition of a merge is read again at the one head it lands",
# and of the entries that change it.
set -euo pipefail
repo=ahrav/factory-runtime
refuse() {
    echo "merge.sh: $*" >&2
    exit 1
}
number=${1:?usage: merge.sh NUMBER}

# What keeps the commit $1 from being green, on one line, and nothing where it is green. Each answer
# is a list of pages. The count that the host names tells whether all of it was read.
red() {
    local said
    said=$(jq -rn --slurpfile runs <(gh api --paginate --slurp \
        "repos/$repo/commits/$1/check-runs?filter=all&per_page=100") \
        --slurpfile statuses <(gh api --paginate --slurp \
            "repos/$repo/commits/$1/status?per_page=100") '
        ($runs | first) as $runs | ($statuses | first) as $statuses |
        def whole(list): length > 0 and .[0].total_count == (map(list | length) | add);
        def failed: IN("failure", "timed_out", "startup_failure", "action_required");
        [$runs[].check_runs[]] as $all |
        ($all | group_by([.app.id, .name]) | map(max_by(.id))) as $last |
        if ($runs | whole(.check_runs)) and ($statuses | whole(.statuses)) | not
        then "the list of checks was not read whole" else empty end,
        ($all[] | select(.conclusion | failed) | "\(.name) ended with \(.conclusion)"),
        ($all[] | select(.status != "completed") | "\(.name) is \(.status)"),
        ($last[] | select(.status == "completed") |
            select(.conclusion | failed or IN("success", "neutral", "skipped") | not) |
            "\(.name) ended with \(.conclusion)"),
        ($statuses[].statuses[] | select(.state != "success") |
            "the status \(.context) is \(.state)"),
        if any($last[]; .name == "checks" and .app.slug == "github-actions" and
            .conclusion == "success")
        then empty else "no run of checks has passed" end') || {
        echo "the list of checks does not read"
        return
    }
    echo "${said//$'\n'/, }"
}

pull=$(gh pr view "$number" -R "$repo" --json headRefOid,state,isDraft,baseRefName)
head=$(jq -r .headRefOid <<<"$pull")
[[ $head =~ ^[0-9a-f]{40}$ ]] || refuse "the pull request $number shows no head"
jq -e '.state == "OPEN" and .isDraft == false and .baseRefName == "main"' <<<"$pull" >/dev/null ||
    refuse "$number is no open pull request on main that is ready: $pull"
why=$(red "$head")
[ -z "$why" ] || refuse "$head is not green: $why"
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
