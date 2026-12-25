# The rollback rehearsal of v0.2.0

## Release

factory-runtime v0.2.0, the tag `v0.2.0`.

## Run

One run of the rehearsal's case with the release before as its base, by the kind's command of
`docs/RELEASING.md`. The case moves one update between two builds' workers by a transfer, each way:

- The commit: be960974a0460be2aede583bb8191eed49fefda1. It is the release's commit: the tag `v0.2.0`
  names it.
- The pair: that commit and v0.1.0's, 521b75be2114ac6b7b60acac5163492b9ddc075e, which the tag
  `v0.1.0` names. The stage's line states it: the earlier build of
  521b75be2114ac6b7b60acac5163492b9ddc075e, beside HEAD.
- The clone: made with no credential and checked out detached by the commit's id, with a new, empty
  target directory and a new, empty cache of `./check.sh`.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 19.0.

## Commands

The command ran once, behind `timeout 40m`, inside which it ended. The clone and the checkout ran
ahead of it, and their own statuses were not written down: behind the run the clone's `HEAD` read as
the commit under `Run`. The command names the kind's one case:

| Command | Status | Counts |
|---|---|---|
| `FACTORY_RUNTIME_REPLAY_BASE=v0.1.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once` | 101 | plain tests: 1241 passed, 0 failed, 197 ignored; stack cases: 0 passed, 1 failed |

The counts are sums over cargo's lines `test result:` in the output, its standard output and its
standard error kept together in one log: the plain tests' ahead of the line that begins
`check.sh: the command given on`, and the command's own behind it. So the one stack case is the
case that the command names.

The kind rests on that case, which failed: its line ends in `FAILED`, behind the stage's line that
names the commit of v0.1.0. The case lets each of its three runs go on to an end of its own, and
each failed at the step its message names, as `docs/VERIFICATION.md` numbers the steps under "The
cutover and the rollback rehearsed":

- `rehearsal-forward`, from v0.1.0 to v0.2.0, at step 5: the transfer that v0.2.0 sent for v0.1.0's
  update ended at status 3, with no outcome in 15 seconds.
- `rehearsal-back`, from v0.2.0 to v0.1.0, which is the way of the rollback, at step 5: the transfer
  that v0.1.0 sent for v0.2.0's update ended at status 3, with no outcome in 15 seconds.
- `rehearsal-closed`, at step 12: the `record` of v0.2.0, asked for a duty that v0.1.0 had closed,
  ended at status 3.

The cause is a declared break of replay between v0.1.0 and v0.2.0, in both directions: the engine's
names for an update and for its task queue changed (pull request 249). A worker of either release
takes no task of the other's updates. `docs/UPGRADING.md` declares the break under "From v0.1.0 to
v0.2.0 and back" and states these ends under "What the replay's stage shows for a pair".

The same case passed in the clean checkout's run that `checks.md` beside this file states, on the
release's commit and that commit's first parent, 3a15bb6d5a2d657793fb6447e1b51cc0e094acde. It showed
the rehearsal's three properties there, each way:

- At most one writer: each version of the duty had one holder, the worker of each side of the stop
  completed each workflow task of its side, and the change stood once in the target.
- A former holder's late action refused: the application under version 1, run again once the target
  stored version 2, ended at status 3 with the target unchanged.
- An uncertain effect read ahead of a retry: the application whose end was lost was read at the
  target, found present and not applied again.

That pair crosses no release: the two commits have one source under two numbers. The reader's check
does not count this run, since it stands outside the table.

## Run it again

A reader needs the README's prerequisites and no credential; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach be960974a0460be2aede583bb8191eed49fefda1 &&
        FACTORY_RUNTIME_REPLAY_BASE=v0.1.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once

A reader keeps the run's standard output and standard error together, in one log, and compares its
status, 101; the counts, summed as under `Commands`; the commit in its line
`check.sh: the earlier build of <commit>, beside HEAD` with the pair under `Run`; the case's line
behind it, which ends in `FAILED`; and the steps that the messages of the three runs name.
A run that ends above status 0 with no line of the case is read by the rule for a reader's run
under "The records" of `docs/RELEASING.md` on `main`.

## What this record does not show

- The three properties on a pair with v0.1.0: no run shows them there.
- An update that moves between v0.1.0 and v0.2.0. An operator ends each open update under the
  release that started it, ahead of the other release's first worker, as `docs/UPGRADING.md` has the
  order of a move.
- More than one update each way, moved by one transfer at one place, the application of the
  owner's answer. `docs/VERIFICATION.md` lists what else the case does not establish.
- A rollback of an installation, or a live target: the case ran against the local stack that
  `./check.sh` starts, on the shipped example.
- A run on another platform: the command ran once, on Linux on aarch64.
- What a reader cannot run again: the platform of the run and that its clone was anonymous rest on
  this record alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
