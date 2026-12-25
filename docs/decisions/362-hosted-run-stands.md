## 2026-12-25: The hosted run stands for the other party's run

**Decision:** this entry changes "Hosted CI runs the README's checks on each pull
request" (docs/decisions/323-hosted-ci.md). A head whose job `checks` passed
needs no second run of the same checks by another party. A merge queue lands a
ready pull request with that job passed, no open thread and, for a campaign's
head, the campaign's approval, by
`.github/merge.sh`, every five minutes. A pull request that should wait is a
draft. The queue leaves a change of `.github/` to its author.

**Reason:** the owner's word of 25 December 2026, given to the maintainers, that
the queue merges on the approval and the hosted checks alone.

**What would change it:** the owner's word, or a fault on `main` that the second
run would have found.
