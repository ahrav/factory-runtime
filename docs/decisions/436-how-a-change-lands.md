## 2026-12-25: How a change lands

This takes the place of every earlier entry on merges, hosted checks and approvals. The earlier texts stand at
the tag `temporal-part`.

**Decision:** a change lands by a pull request whose head has the job `checks` green and no open thread.

- The job `checks` of `.github/workflows/checks.yml` runs every check of the README on arm64, whatever the
  change. `main` runs the same job on amd64 as well.
- A merge queue lands such a head every five minutes by `.github/merge.sh`. A pull request that should wait is a
  draft. [A hold on a merge](463-a-hold-on-a-merge.md) says how another session holds one, and what ends it. A
  change of `.github/` is landed by its author with the same command, since it can change what a green check means.
- Every other change is landed by the queue. A hand lands one with `merge.sh` in three cases alone: a `STOP` file
  holds the queue, `main` is red and this change makes it green, or the queue made no pass for an hour. A comment on
  the pull request says which of the three it was, and how the session saw it.
- A pull request stays a draft to its end where a provider's filter stopped a reader of it. The ready mark starts a
  reader at the code host, and that one can be of the same provider. The session that holds the change lands it by
  hand: a reader of another maker than the author's has read the whole change at that head and found no blocker, and
  the head has every check green and no open thread, as `merge.sh` asks for them. Then it pushes a merge of that
  head onto the newest `main`, and the code host closes the pull request with it. A comment names the head, the
  maker of the reader and what the reader ran.
- `merge.sh` reads every check of the exact head and the review threads right ahead of the merge, and hands the code
  host that commit. An open thread holds the pull request.
  A failure at a head holds that head. Behind the merge it reads once more and reports on the pull request.
- No merge waits for the owner's word or act, a change of `AGENTS.md`, of a decision or of a workflow
  among them.
- A run at work on `main` is never cancelled: the queue reads it. Of the commits that wait behind it, the newest
  alone gets a run.

**Reason:** the repository has no branch protection, so the command is what holds a red head back. The owner
asked on 25 December 2026 for one merge program for every repository, for all checks on every pull request,
and for no approval of his.

**The price:** a fault that amd64 alone shows is found on `main`, behind the merge. The queue then takes the
landings back that stand behind the last green commit.

**Added on 30 December 2026:** the line on every other change. Four changes of `kit-store` had landed by hand in seven
hours, three of them four seconds behind their ready mark, so no hold of the queue and no review could come in
between. `merge.sh` cannot refuse this by itself: the queue runs the same file, and it runs the one version that a
session has read, so a change of the file ends the landings until the queue has joined again.

**Added on 2 January 2027:** the line on a draft. The owner's order of 1 January 2027 sends a stopped request to
another provider and never again to the one that stopped it. Two changes of `kit-store` were read whole that way, and
the ready mark would have sent both back.

**What would change it:** branch protection on `main`, which would refuse a red head for every caller.
