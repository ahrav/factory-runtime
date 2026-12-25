## 2026-12-24: The check that a withdrawn row stays holds its two tables as the status check holds one

**Decision:** `release/withdrawals.sh` reads the table at `refs/remotes/origin/main` and at `HEAD` by
the id that each commit's tree names, to 1048576 bytes, with no NUL byte and held to that id, and
ends at status 2 with one line of the side where that fails. Its reader is the one of
`release/status.sh`, in a copy: a case of `tests/status_check.rs` holds the two to one text. Outside
that reader, both scripts keep what they read out of the environment of each program they start. The
status check ends at status 2 in a partial clone, where a table that stands could read as missing, so
it has no setting against git's fetch of a promised object, as `release/withdrawals.sh` has.

**Reason:** a store of other bytes could hide a withdrawn row that a change drops. The status check
stays one file, which a reader runs with `sh`, `git` and `awk` alone, so no file is shared.

**What would change it:** a third script that reads the table, or a reader who takes two files.
