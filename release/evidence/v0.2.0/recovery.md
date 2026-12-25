# The recovery cases of v0.2.0

## Release

factory-runtime v0.2.0, the tag `v0.2.0`.

## Run

The run that `checks.md` beside this file states, read here for its cases of recovery:

- The commit: be960974a0460be2aede583bb8191eed49fefda1. It is the release's commit, the one the
  tag `v0.2.0` names.
- The clone: made with no credential and checked out detached by the commit's id.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 19.0.
- The binary's sha256, the 64 hex digits that the line's last command printed:
  6eb6d9f6af9ed4684bd25536c2eb12865bd74ebc3ecb0d6e88d2841621c8ac84

## Commands

The clean checkout's line ran once, as `checks.md` states it under `Commands`: each command joined
to the one ahead of it by `&&`, one status, 0, for the whole line, and the last line of `./check.sh`
`check.sh: passed`:

| Command | Status | Counts |
|---|---|---|
| `git clone`, as the line has it | 0 | |
| `git checkout --detach`, by the commit's id | 0 | |
| `export CARGO_TARGET_DIR` | 0 | |
| `export FACTORY_RUNTIME_COMMIT` | 0 | |
| `unset FACTORY_RUNTIME_REPLAY_BASE` | 0 | |
| `export RUSTFLAGS` | 0 | |
| `export CFLAGS` | 0 | |
| `cargo build --locked` | 0 | |
| `./check.sh` | 0 | plain tests: 1241 passed, 0 failed, 197 ignored; stack cases: 197 passed, 0 failed; the outage's case alone: 1 passed, 0 failed |
| `objcopy`, as the line has it | 0 | |
| `sha256sum`, as the line has it | 0 | |

The kind rests on three of the 197 stack cases, each a test of `tests/stack_update.rs` that the
run's output reads as `ok`. Each case's end is what its source at the commit asserts:

- **The owner does not answer:**
  `the_successor_completes_inside_the_deadline_where_the_lead_stopped`. Nobody answers in the
  owner's name by the duty's deadline; the successor's answer ahead of that deadline starts no
  application, the successor's instruction is seen only with that deadline passed, the target
  refuses an application under the owner's version, and a late answer in the owner's name starts no
  application. Its end: the successor's next answer starts the application, the request ends at
  status 0 inside its own deadline, and the result reads `completed`, answered by the successor,
  with the change in the dashboard once.
- **A worker starts late:**
  `a_late_worker_finds_the_duty_handed_off_and_the_deadline_from_the_start`. The owner answers
  ahead of the duty's deadline while no worker runs; the worker starts behind the duty's
  deadline and ahead of the request's, and nobody answers again. Its end: the owner's answer
  starts no application, the successor's instruction is the one laid, and the update fails at
  `assignment` with the dashboard unchanged and no answer named; the request ends above status
  0, and its reply comes no earlier than the request's deadline, counted from the request's
  acceptance, and earlier than the duty's deadline added to it.
- **A worker is stopped:**
  `a_worker_stopped_over_an_open_application_ends_behind_it_and_the_update_completes`. The case
  sends SIGTERM to the worker once it sees the applier's start, and holds the applier at a gate
  until the worker has said that it waits for its commands. Its end: the worker ends at status 0
  with the dashboard changed and the application's end reported; with a second worker started,
  the request ends at status 0 and the result reads `completed` under the owner's answer, the
  applier having started once.

## Run it again

A reader needs the README's prerequisites and `objcopy` of GNU binutils, no credential, and
paths of the clone, of the cargo home and of the target directory with no white space. The line
as `docs/RELEASING.md` has it at the commit, whole, with the commit's id in the place of
`<commit>`; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach be960974a0460be2aede583bb8191eed49fefda1 && export CARGO_TARGET_DIR="$(mktemp -d)" &&
        export FACTORY_RUNTIME_COMMIT="$(git rev-parse --verify HEAD)" &&
        unset FACTORY_RUNTIME_REPLAY_BASE &&
        export RUSTFLAGS="--remap-path-prefix=$PWD=/factory-runtime --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$CARGO_TARGET_DIR=/factory-runtime/target" &&
        export CFLAGS="-ffile-prefix-map=$PWD=/factory-runtime -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$CARGO_TARGET_DIR=/factory-runtime/target" &&
        cargo build --locked && ./check.sh &&
        objcopy --strip-debug --remove-section=.note.gnu.build-id "$CARGO_TARGET_DIR/debug/factory-runtime" "$CARGO_TARGET_DIR/factory-runtime.stripped" &&
        sha256sum <"$CARGO_TARGET_DIR/factory-runtime.stripped"

A reader keeps the line's standard output and standard error together, in one log, and compares
the line's status, 0; the last line of `./check.sh`; the counts, summed by the `awk` line of "The
records" in `docs/RELEASING.md`; the three cases' lines behind the line of `./check.sh` that begins
`check.sh: the ignored tests on`, each ending in `ok`; each case's source at the commit with its end
above; and, on this record's platform with its two compilers, the 64 hex digits that the last
command prints with the sum under `Run`.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- A kill with a lost acknowledgement: none of the three cases is one. In the third the worker
  is sent SIGTERM and ends at status 0 with the application's change made and reported.
- The run's further cases, on which this record does not rest. Among those of a killed, a lost
  and a late worker,
  `effect::a_crash_behind_the_effect_is_read_before_a_retry_and_completes_once`,
  `transfer::a_restart_behind_the_duty_deadline_keeps_the_record_and_hands_the_duty_on`,
  `address::a_resolution_whose_worker_was_lost_is_taken_again_inside_the_duty_deadline`,
  `address::three_resolutions_lost_in_turn_leave_the_update_to_the_next_worker` and
  `a_worker_behind_the_deadline_fails_the_assignment_with_nothing_laid` passed among the 197;
  this list is not whole.
- That a reader's sum is equal: `checks.md` says what the sum does not show.
- A rollback, or a recovery on a live target: each case ran against the local stack that
  `./check.sh` starts, on a copy of the shipped example with its dashboard as the target, the
  third with an applier the case made.
- The time of a recovery: the budget's recovery line is not measured, as `budgets.md` says.
- How often a case passes, or a run on another platform: each case ran once, on Linux on
  aarch64.
- What a reader cannot run again: the platform of the run and that its clone was anonymous rest
  on this record and on the clean checkout's record alone.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
