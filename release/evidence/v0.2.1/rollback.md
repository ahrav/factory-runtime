# The rollback run of v0.2.1

## Release

factory-runtime v0.2.1, the tag `v0.2.1`.

## Run

One run of the replay's case with the release before as its base, by the kind's command of
`docs/RELEASING.md`. The case carries one update across two builds of the runtime, each way:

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
| `FACTORY_RUNTIME_REPLAY_BASE=v0.2.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output replay::an_update_ends_under_the_other_build_with_its_history_replayed` | 0 | plain tests: 1303 passed, 0 failed, 202 ignored; stack cases: 1 passed, 0 failed |

The counts are sums over cargo's lines `test result:` in the output, its standard output and its
standard error kept together in one log: the plain tests' ahead of the line that begins
`check.sh: the command given on`, and the command's own behind it. So the one stack case is the
case that the command names. The last line of the log is `check.sh: passed`.

The kind rests on that case, which passed: its line ends in `ok`, behind the stage's line that names
the commit of v0.2.0. It made four runs: each build alone, `head-alone` and `earlier-alone`, and the
two crossings. `earlier-to-head` starts its update under v0.2.0 and ends it under v0.2.1;
`head-to-earlier` starts it under v0.2.1 and ends it under v0.2.0, which is the way of the rollback.
The first worker is killed at the wait for the owner's answer, and the second replays the history
that the first wrote. By the case's assertions each run ended with a completed result in the owner's
name, the request's line once in the target, and no failed and no timed-out workflow task, and each
workflow task was completed by the worker of its side of the stop.

`docs/REPLAY-BREAKS.md` declares no break between the two releases. The two builds differ in `src/`:
in the polls of the worker of the activities (pull request 320), in the
reconciler of `src/deployment/mod.rs`, which takes a limit that `kit-store` alone sets (pull request
354), and in one unit case (pull request 367).

## Run it again

A reader needs the README's prerequisites and no credential; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach d38bd3855bbca4e7c9ed3f59bad3b7c01c3753d8 &&
        FACTORY_RUNTIME_REPLAY_BASE=v0.2.0 ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output replay::an_update_ends_under_the_other_build_with_its_history_replayed

A reader keeps the run's standard output and standard error together, in one log, and compares its
status, 0; the counts, summed as under `Commands`; the commit in its line
`check.sh: the earlier build of <commit>, beside HEAD` with the pair under `Run`; the case's line
behind it, which ends in `ok`; and the case's own lines, which name the program of each side of the
stop. A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- An update that crosses at any other wait than the one for the owner's answer. The rehearsal's
  record beside this file holds one more place, an open application.
- The stage's second case,
  `replay::an_update_behind_a_failed_install_ends_under_the_other_build`: the command runs the named
  case alone, and the kind does not rest on the second.
- A rollback of an installation, or a live target: the case ran against the local stack that
  `./check.sh` starts, on the shipped example.
- A crash of the server or of the database, a second engine, or more than one host.
- A run on another platform: the command ran once, on Linux on aarch64.
- What a reader cannot run again: the platform of the run and that its clone was anonymous rest on
  this record alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
