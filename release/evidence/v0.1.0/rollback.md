# The rollback runs of v0.1.0

## Release

factory-runtime v0.1.0, the tag `v0.1.0`.

## Run

Two runs of `./check.sh`, whose replay stage builds an earlier commit beside the head and carries
one update across the two builds, each way. The release's tree holds no such stage, so the runs
are of a later tree:

- The commit: d02db250bcf01ad2d94ece084b13c55b9a2998bf. It is a commit of `main` behind the tag
  and not the release's commit.
- The first run's pair: that commit and its first parent,
  8da4567fca0e6745f461c3186bede4dd02ccf29e, which the stage takes by itself where it is given no
  base.
- The second run's pair: that commit and the release's,
  521b75be2114ac6b7b60acac5163492b9ddc075e, which the tag `v0.1.0` names.
- The clone: made with no credential, reading no git configuration of the user or the system,
  and checked out detached by the commit's id.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 17.12.

## Commands

Each command ran once, in this order, each run of `./check.sh` behind `timeout 40m`, inside which
it ended:

| Command | Status | Counts |
|---|---|---|
| `git clone` | 0 | |
| `git checkout --detach`, by the commit's id | 0 | |
| `./check.sh` | 0 | plain tests: 574 passed, 0 failed, 98 ignored; stack cases: 98 passed, 0 failed; the outage's case alone: 1 passed, 0 failed |
| `FACTORY_RUNTIME_REPLAY_BASE=v0.1.0 ./check.sh` | 0 | plain tests: 574 passed, 0 failed, 98 ignored; stack cases: 98 passed, 0 failed; the outage's case alone: 1 passed, 0 failed |

The counts are sums over cargo's lines `test result:` in the output of `./check.sh`, its standard
output and its standard error kept together in one log: the plain tests' ahead of its line that
begins `check.sh: the ignored tests on`, the stack's cases' behind that line, and the outage's
case behind the line `check.sh: the outage's case alone on the stack`. The 98 tests that the plain
run ignored are the stack's cases; the outage's case is one of them, does nothing among them and
runs in its own step.

Both runs ended with the line `check.sh: passed`. Neither printed the stage's line on equal
sources, so the two builds of each pair differ in `src`, `Cargo.toml` or `Cargo.lock`. The kind
rests on one case, which passed in both:
`replay::an_update_ends_under_the_other_build_with_its_history_replayed`. It starts an update
under one build's worker, kills that worker at the wait for the owner's answer and ends the update
under the other build's, once each way, with no failed and no timed-out workflow task. The way
from the later build to the earlier one is the rollback.

## Run it again

A reader needs the README's prerequisites and no credential; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach d02db250bcf01ad2d94ece084b13c55b9a2998bf &&
        ./check.sh && FACTORY_RUNTIME_REPLAY_BASE=v0.1.0 ./check.sh

A reader keeps each run's standard output and standard error together, in one log, and compares
its status; the counts, summed as under `Commands`; the commit in its line
`check.sh: the earlier build of <commit>, beside HEAD` with the pair under `Run`; and the replay
case's line behind the line that begins `check.sh: the ignored tests on`, which ends in `ok`.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- More than one schedule at one wait for each pair: one update, crossed at its wait for the
  owner's answer behind an answer that the record kept out. Other schedules, other waits and the
  open updates of an installation are not shown.
- That any other update crosses between v0.1.0 and a later build. `docs/UPGRADING.md` names
  updates of that pair that do not, and its rule, that every open update ends under the build
  that started it, holds at status 0 as well.
- The rehearsal of a cutover and a rollback, which moves an update by a transfer: the tree at this
  commit does not hold it. `rehearsal.md` beside this file is its record, and
  `docs/UPGRADING.md` says how it ends with v0.1.0 as the other build.
- A rollback of an installation, or a live target: the cases ran against the local stack that
  `./check.sh` starts, on the shipped example.
- That a run at the commit passes each plain test. Neither run recorded here failed
  `a_failure_prints_at_most_16384_bytes_of_a_log_cut_behind_the_mask` of `tests/one_command.rs`,
  a plain test; the commit can fail it by chance, and a run that fails there runs no stack case.
  The commit 2b47defa1b55b2f3ef06f92beddd700da262fd24 of `main` repairs it.
- How often a case passes, or a run on another platform: each command ran once, on Linux on
  aarch64.
- What a reader cannot run again: the platform of the runs and that their clone was anonymous rest
  on this record alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
