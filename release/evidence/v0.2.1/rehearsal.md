# The rollback rehearsal of v0.2.1

## Release

factory-runtime v0.2.1, the tag `v0.2.1`.

## Run

One run of the rehearsal's case with the release before as its base, by the kind's command of
`docs/RELEASING.md`. The case moves one update between two builds' workers by a transfer, each way:

- The commit: d38bd3855bbca4e7c9ed3f59bad3b7c01c3753d8. It is the release's commit: the tag `v0.2.1`
  names it.
- The pair: that commit and v0.2.0's, be960974a0460be2aede583bb8191eed49fefda1, which the tag
  `v0.2.0` names. The stage's line states it: the earlier build of
  be960974a0460be2aede583bb8191eed49fefda1, beside HEAD.
- The clone: made with no credential and checked out detached by the commit's id, with a new, empty
  target directory and a new, empty cache of `./check.sh`.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 19.0.

## Commands

Each command ran once, in this order, the last behind `timeout 40m`, inside which it ended. The last
command names the kind's one case:

| Command | Status | Counts |
|---|---|---|
| `git clone` | 0 | |
| `git checkout --detach`, by the commit's id | 0 | |
| `FACTORY_RUNTIME_REPLAY_BASE=v0.2.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once` | 0 | plain tests: 1303 passed, 0 failed, 202 ignored; stack cases: 1 passed, 0 failed |

The counts are sums over cargo's lines `test result:` in the output, its standard output and its
standard error kept together in one log: the plain tests' ahead of the line that begins
`check.sh: the command given on`, and the command's own behind it. So the one stack case is the
case that the command names. The last line of the log is `check.sh: passed`.

The kind rests on that case, which passed: its line ends in `ok`, behind the stage's line that names
the commit of v0.2.0. `rehearsal-forward` moves its update from v0.2.0 to v0.2.1, and
`rehearsal-back` from v0.2.1 to v0.2.0, which is the way of the rollback. The case kills the first
worker behind the change of the target and ahead of its acknowledgement, and moves the duty to the
successor by the other build's `transfer`. By its assertions, which `docs/VERIFICATION.md` numbers
under "The cutover and the rollback rehearsed", each way showed three properties:

- At most one writer: each version of the duty had one holder, the worker of each side of the stop
  completed each workflow task of its side, and the change stood once in the target.
- A former holder's late action refused: the application under version 1, run again once the target
  stored version 2, ended at status 3 with the target unchanged.
- An uncertain effect read ahead of a retry: the application whose end was lost was read at the
  target, found present and not applied again.

Beside them one duty that v0.2.0 had closed read out under v0.2.1 with every member of v0.2.0's own
read-out at an equal value.

## Run it again

A reader needs the README's prerequisites and no credential; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach d38bd3855bbca4e7c9ed3f59bad3b7c01c3753d8 &&
        FACTORY_RUNTIME_REPLAY_BASE=v0.2.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once

A reader keeps the run's standard output and standard error together, in one log, and compares its
status, 0; the counts, summed as under `Commands`; the commit in its line
`check.sh: the earlier build of <commit>, beside HEAD` with the pair under `Run`; the case's line
behind it, which ends in `ok`; and the case's own lines, which name the program of each side of the
stop. A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- More than one update each way, moved by one transfer at one place, the application of the
  owner's answer. `docs/VERIFICATION.md` lists what else the case does not establish.
- Writers at the target that overlap: the late application ran once, behind the update's end.
- A rollback of an installation, or a live target: the case ran against the local stack that
  `./check.sh` starts, on the shipped example.
- A crash of the server or of the database, a second engine, or more than one host.
- A run on another platform: the command ran once, on Linux on aarch64.
- What a reader cannot run again: the platform of the run and that its clone was anonymous rest on
  this record alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
