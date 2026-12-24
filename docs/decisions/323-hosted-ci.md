## 2026-12-24: Hosted CI runs the README's checks, and "CI is green" rests on it

**Decision:** this entry changes "What "CI is green" means while no hosted check
runs the project's checks", "The independent run has passed, and every expected
check is present" and "Every condition of a merge is read again at the one head
it lands". `.github/workflows/checks.yml` runs every check the README names on
each pull request, on the code host's own runners. Its job `checks` passes only
where each part passed, and it is expected on every head.

A passed run of `checks` on the head stands for two records that a session made
by hand: the results in the pull request's body, and the other party's run. The
code host starts that run at each push and reports it under an identity of its
own, from which no run of an author posts. A pull request that changes
`check.sh` or `.github/workflows/checks.yml` changes what that run checks, so it
still needs the other party's run.

An agent merges with `.github/merge.sh NUMBER`. Right before the merge it reads
every check run and every commit status of the exact head, refuses the head
where one is pending, has not passed or has ever failed there, or where `checks`
is absent, and hands the merge that commit id. Behind the merge it reads them
once more and reports that read on the pull request, as "The last read and the
merge are two consecutive operations, and a deleted report stays a stated limit"
asks. The command reads no comment, so the agent looks for a failure or a hold of
a review that stands in one. The rest of the entries stands.

This rests on the owner's instruction of 24 December 2026 to the session that
wrote it: run the README's checks in hosted CI, update these entries to match,
and confirm that every check is green on the exact head right before a merge.
No public place shows that instruction. A reader who needs one asks the owner.

**Reason:** the first two entries name a hosted check of this kind as what would
change them, and a hand-made record has let `main` hold two cases that fail on
the hosted runners. The repository has no branch protection, so the command is
what holds a red head back.

**What would change it:** branch protection on `main`, which would refuse a red
head for every caller, or the owner's word.
