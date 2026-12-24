# The rollback rehearsal of v0.1.0

## Release

factory-runtime v0.1.0, the tag `v0.1.0`.

## Run

A run of `./check.sh`, whose stack cases hold the rehearsal of a cutover and a rollback. The
release's tree holds no such case, so the run is of a later tree:

- The commit: b9bd833e5e53551408383d580d0f9691551472d4. It is not the release's commit. It is
  the head of pull request 164 ahead of the commit that adds this record, and the pull request's
  landing, a merge commit, keeps it in the history of `main`.
- The pair: that commit and d02db250bcf01ad2d94ece084b13c55b9a2998bf, the commit of `main` it
  stands on, which the run named as its base. No build of v0.1.0 is in the pair.
- The tree: checked out detached by the commit's id, in a worktree of the author's clone.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 17.12.

## Commands

The table holds the command's second run at the commit; the first ended above status 0 by a case
that is not the rehearsal's, and stands in words under `What this record does not show`. Each run
was behind `timeout 40m`, inside which it ended. `<base>` is the second commit of the pair under
`Run`, by its full id:

| Command | Status | Counts |
|---|---|---|
| `FACTORY_RUNTIME_REPLAY_BASE=<base> ./check.sh` | 0 | plain tests: 574 passed, 0 failed, 99 ignored; stack cases: 99 passed, 0 failed; the outage's case alone: 1 passed, 0 failed |

The counts are sums over cargo's lines `test result:` in the output, its standard output and its
standard error kept together in one log: the plain tests' ahead of the line that begins
`check.sh: the ignored tests on`, the stack's cases' behind that line, and the outage's case
behind the line `check.sh: the outage's case alone on the stack`. The 99 tests that the plain run
ignored are the stack's cases; the outage's case is one of them, does nothing among them and runs
in its own step.

The run ended with the line `check.sh: passed`. The stage printed its line that the two builds'
`src`, `Cargo.toml` and `Cargo.lock` are equal, so that the case shows the harness alone.

The kind rests on one case, which passed:
`rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once`. Its end each way,
as its source at the commit asserts it:

- The first build's worker is killed behind the change of the target, with the application's end
  lost, and a transfer moves the duty to the successor.
- The second build's worker takes the update and reads the target; it finds the change present
  and starts no second application, so the line stands once, and the update completes in the
  owner's name.
- The target stores version 2, and the former holder's late application under version 1 is
  refused there at status 3, with the target unchanged.
- No workflow task failed or timed out, and the worker of its side of the stop completed each.
- A duty that the earlier build closed at a failed application is read out under each build to
  equal bytes.

## Run it again

A reader needs the README's prerequisites and no credential; `<dir>` is a new directory, and
`<base>` the second commit of the pair under `Run`, by its full id:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach b9bd833e5e53551408383d580d0f9691551472d4 &&
        FACTORY_RUNTIME_REPLAY_BASE=<base> ./check.sh

A reader keeps the run's standard output and standard error together, in one log, and compares
its status; the counts, summed as under `Commands`; the stage's line on equal sources; and the
rehearsal's line behind the line that begins `check.sh: the ignored tests on`, which ends in `ok`.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- That every run of the command passes. Its first run at the commit ended at status 101: plain
  tests 574 passed, 0 failed and 99 ignored, stack cases 98 passed and 1 failed. The case that
  failed is `the_recoverys_last_result_reads_the_recovery_and_not_the_owners_delay` of
  `tests/workload.rs`, which times two recoveries of the workload. The maintainers read it as one
  that fails by chance and hold it with issue 181. The rehearsal's case and the replay's passed in
  that run, and the outage's step, which stands behind the failed one, did not run in it.
- That a run at the commit passes each plain test. Neither run recorded here failed
  `a_failure_prints_at_most_16384_bytes_of_a_log_cut_behind_the_mask` of `tests/one_command.rs`,
  a plain test; the commit can fail it by chance, and a run that fails there runs no stack case.
  The commit 2b47defa1b55b2f3ef06f92beddd700da262fd24 of `main` repairs it.
- A move between two builds that differ. The two builds of the pair are of equal sources, so the
  case shows its own harness and that each build carries what the other wrote where both are one
  program.
- A move from or to v0.1.0. `docs/UPGRADING.md` says how the stage ends with v0.1.0 as its base
  at a tree that holds the rehearsal, and `rollback.md` beside this file how it ended at one that
  does not.
- More than one update each way, moved by one transfer at one place, the application of the
  owner's answer. `docs/VERIFICATION.md` lists what else the case does not establish.
- A rollback of an installation, or a live target: the case ran against the local stack that
  `./check.sh` starts, on the shipped example.
- A run on another platform: the command ran on Linux on aarch64 alone.
- What a reader cannot run again: the platform of the runs and the first run rest on this record
  alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
