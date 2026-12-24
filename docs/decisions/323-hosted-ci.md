## 2026-12-24: Hosted CI runs the README's checks on each pull request

**Decision:** this entry changes "What "CI is green" means while no hosted check
runs the project's checks", "The independent run has passed, and every expected
check is present" and "Every condition of a merge is read again at the one head
it lands". It takes no condition of them away. A hosted check now runs the
README's checks, so the first entry's title and its reason describe the time
before this one.

`.github/workflows/checks.yml` runs every check the README names on each pull
request, on the code host's own runners. Its job `checks` passes only where each
part passed. It is expected on every head, so a head where it is absent, pending
or red is not green. The pull request's body may name that run as its results of
the README's checks. The other party's run stays a condition.

An agent merges with `.github/merge.sh NUMBER`. Right before the merge it reads
every check run and every commit status of the exact head, refuses the head
where one is pending, has not passed or has ever failed there, or where `checks`
is absent, and hands the merge that commit id. Behind the merge it reads them
once more and reports that read on the pull request, as "The last read and the
merge are two consecutive operations, and a deleted report stays a stated limit"
asks. The command reads no comment, so the agent looks there for the other
party's run, for a recorded failure and for a hold of a review.

**Reason:** the results came from runs by hand, and `main` held two cases that
fail on the hosted runners. The repository has no branch protection, so the
command is what holds a red head back.

**What would change it:** branch protection on `main`, which would refuse a red
head for every caller; or the owner's word that the hosted run stands for the
other party's run.
