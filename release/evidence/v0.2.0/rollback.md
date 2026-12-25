# The rollback run of v0.2.0

## Release

factory-runtime v0.2.0, the tag `v0.2.0`.

## Run

One run of the replay's case with the release before as its base, by the kind's command of
`docs/RELEASING.md`. The case carries one update across two builds of the runtime, each way:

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
| `FACTORY_RUNTIME_REPLAY_BASE=v0.1.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output replay::an_update_ends_under_the_other_build_with_its_history_replayed` | 101 | plain tests: 1241 passed, 0 failed, 197 ignored; stack cases: 0 passed, 1 failed |

The counts are sums over cargo's lines `test result:` in the output, its standard output and its
standard error kept together in one log: the plain tests' ahead of the line that begins
`check.sh: the command given on`, and the command's own behind it. So the one stack case is the
case that the command names.

The kind rests on that case, which failed: its line ends in `FAILED`, behind the stage's line that
names the commit of v0.1.0. It started its four runs: each build alone, `head-alone` and
`earlier-alone`, and the two crossings, `earlier-to-head` and `head-to-earlier`. It ended in
`earlier-alone`, which has v0.1.0 on both sides of the stop, at its first assertion on a queue's
name: the first workflow task behind the stop went to the queue
`factory-runtime-dashboard-update`, and the case asks for the head's,
`factory-runtime-target-update`. The case judged neither crossing.

The cause is a declared break of replay between v0.1.0 and v0.2.0, in both directions: the engine's
names for an update and for its task queue changed (pull request 249). `docs/UPGRADING.md` declares
it under "From v0.1.0 to v0.2.0 and back" and states this end under "What the replay's stage shows
for a pair". So no update crosses between the two releases, and the way of the rollback, from
v0.2.0 back to v0.1.0, is not shown.

Beside it, the same case over the release's commit and that commit's first parent,
3a15bb6d5a2d657793fb6447e1b51cc0e094acde: it passed in the clean checkout's run that `checks.md`
beside this file states, whose `./check.sh` ended at status 0. That pair crosses no release: the two
commits have one source under two numbers. The reader's check does not count this run, since it
stands outside the table.

## Run it again

A reader needs the README's prerequisites and no credential; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach be960974a0460be2aede583bb8191eed49fefda1 &&
        FACTORY_RUNTIME_REPLAY_BASE=v0.1.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output replay::an_update_ends_under_the_other_build_with_its_history_replayed

A reader keeps the run's standard output and standard error together, in one log, and compares its
status, 101; the counts, summed as under `Commands`; the commit in its line
`check.sh: the earlier build of <commit>, beside HEAD` with the pair under `Run`; the case's line
behind it, which ends in `FAILED`; and the case's own message, which names the run `earlier-alone`
and the two queues.
A run that ends above status 0 with no line of the case is read by the rule for a reader's run
under "The records" of `docs/RELEASING.md` on `main`.

## What this record does not show

- An update that crosses between v0.1.0 and v0.2.0, in either direction. An operator ends each open
  update under the release that started it, ahead of the other release's first worker, as
  `docs/UPGRADING.md` has the order of a move.
- What each crossing of the pair does behind the stop: the case ended with both under way and judged neither.
- The stage's second case,
  `replay::an_update_behind_a_failed_install_ends_under_the_other_build`: the command runs the named
  case alone, and the kind does not rest on the second.
- A rollback of an installation, or a live target: the case ran against the local stack that
  `./check.sh` starts, on the shipped example.
- A run on another platform: the command ran once, on Linux on aarch64.
- What a reader cannot run again: the platform of the run and that its clone was anonymous rest on
  this record alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
