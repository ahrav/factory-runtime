## 2026-12-22: Which ref a short name reads, what the status check's dates bound, and what runs ahead of a change of the table

**Decision:** this entry adds three decisions to the entry of 2026-12-22, "What
the project states of a release today, as a table on `main` and a reader's
check" (`docs/decisions/157-release-status.md`), which stays as written on
every other point. A short `--ref` of `release/status.sh` is the
remote-tracking branch of that name alone. The check words each bound on a run
or a withdrawal as one by the dates that the commits state. Each change of the
table runs `release/withdrawals.sh` at its head ahead of its landing, which
ends above 0 where the head lacks a row that `main` reads `withdrawn`.

**Reason:** by git's rules a tag of the short name would give another view:
with a tag `origin/main` one commit below the branch, the check read `current`
for a release that the branch reads `withdrawn`. A commit's date is what its
committer states, and a landing dated ahead of its record's commit printed an
inverted window as a bound. A merge can bring a withdrawn row back to
`current`, and the check, which reads one view, cannot see that; the script
compares the head's table with `main`'s. It leaves a maintainer who does not
run it.

**What would change it:** for the ref, a reader who needs a tag or a local
branch by its short name, where the full name serves today; for the bounds, an
instant that another party than the committer vouches for; for the script, a
check that every landing on `main` runs without a maintainer's act.
