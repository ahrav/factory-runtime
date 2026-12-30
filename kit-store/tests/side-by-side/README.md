# The cases of the review of #546

Each case ran at `54e767197` (checks side by side) and at `b593df8d0` (the `main` before it). They print what happens and assert little, so compare the
output of the two builds. Each shell file needs `CARGO_TARGET_DIR` with a debug build of `kit-store` in it, and starts in the root of the checkout with the
files of this directory beside it.

| File | What it runs |
|---|---|
| `review-fixture.sh` | One campaign with checks beside a held one; an `after` that needs what a check holds; a file that goes from one kit to another; a `tree_from` that an `after` changes |
| `more.sh cache` | A check that finds the index which the check of another campaign made |
| `more.sh fds`, `locks`, `restore` | A pass with few file descriptors; the locks during four checks; one failed write of the selection behind a failed check, with `one-fault.rs` as a preloaded library |
| `extra-order.sh` | A `ready` that needs the new launcher of another campaign; a kill in the checks of six campaigns |
| `new-word.sh` | A hold that comes during a check which fails |
| `mutation-fixtures.sh`, `small-mutations.sh` | Two planted breaks that no case of the change found |
| `fleet-run.sh` with `fleet-cases.rs`, `fleet-leave.rs`, `trial-run.sh` with `trial-case.rs`, `phase-run.sh` with `phase.rs` | A freeze during the checks; a `leave` behind a kill at a campaign with an active component; the verdict of a trial; the launchers during a later check |
