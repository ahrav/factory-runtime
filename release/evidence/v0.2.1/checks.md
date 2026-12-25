# The local checks of v0.2.1

## Release

factory-runtime v0.2.1, the tag `v0.2.1`.

## Run

One run of the clean checkout's line of `docs/RELEASING.md`, "Behind the landing", step 1, whole. A
party that wrote none of the release made it ahead of the tag, and the tag was then made at its
commit:

- The commit: d38bd3855bbca4e7c9ed3f59bad3b7c01c3753d8. It is the release's commit: the tag `v0.2.1`
  names it, as `git rev-parse --verify 'refs/tags/v0.2.1^{tag}^{commit}'` prints in a clone.
- The clone: made with no credential, by a user with no git configuration of its own, and checked
  out detached by the commit's id. The cargo home and the cache of `./check.sh` were new and empty,
  set by `CARGO_HOME` and `FACTORY_RUNTIME_CACHE` ahead of the line.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 19.0.
- The binary's sha256, the 64 hex digits that the line's last command printed:
  fde89f1536192ce30ca2b4644edc8a9d58512ebd9a7203c4ae738ea69be18e34

## Commands

The line ran once, in one shell. Its commands are joined by `&&`, so each ran behind the one ahead
of it at status 0. The shell wrote down the line's one status, 0, which each row states for its
command. The last line of `./check.sh` is `check.sh: passed`.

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
| `./check.sh` | 0 | plain tests: 1303 passed, 0 failed, 202 ignored; stack cases: 202 passed, 0 failed; the outage's case alone: 1 passed, 0 failed |
| `objcopy`, as the line has it | 0 | |
| `sha256sum`, as the line has it | 0 | |

The counts are sums over cargo's lines `test result:` in the line's output, its standard output and
its standard error kept together in one log, by the `awk` line of "The records" in
`docs/RELEASING.md`. The 202 tests that the plain run ignored are the stack's cases. The outage's
case is one of them, does nothing among them and runs in its own step.

By name, the kind rests on the whole-run stack case
`the_whole_run_completes_behind_the_owners_one_answer`, which passed among the 202. Beside it:

- The manifest's test, `the_manifest_names_parts_that_stand_and_the_lock_file_at_its_sum` of
  `tests/release.rs`, passed among the plain tests.
- The adapter's whole-path case,
  `an_update_runs_from_the_table_to_completed_behind_the_owners_own_answer` of `tests/adapter.rs`,
  passed among the 202. It ran `adapter/workshop.sh` on the release's own build, the binary that
  this line built at the release's commit. One command runs it alone:

      ./check.sh cargo test --locked --test adapter -- --ignored --exact an_update_runs_from_the_table_to_completed_behind_the_owners_own_answer --show-output

- The commands of pull request 244, `kit ...`, stand in the release's tree, and
  `tests/deployment.rs` holds them: its 19 tests passed among the plain tests.

The clean checkout's record, restated. It stands as a comment on issue 362 of this repository, the
release's issue, https://github.com/ahrav/factory-runtime/issues/362, and begins "The record of the
clean checkout of `v0.2.1`". It states the run above, since one run serves both records:

- the commit, the platform with its cores, the two compilers' first lines, the database's version
  and the binary's sha256: those under `Run`;
- each command of the line at status 0, and the counts of `./check.sh`: those of the table;
- the manifest's test, the whole-run case and the three cases of recovery, each `ok`;
- the first line of the built binary's `--version`: `factory-runtime 0.2.1+` and the commit's id;
- the earlier build that the line's `./check.sh` took: the commit's first parent.

This record was read from the run's own log. The two records agree in each status, in each count and
in the sum.

## Run it again

A reader needs the README's prerequisites and `objcopy` of GNU binutils, no credential, and
paths of the clone, of the cargo home and of the target directory with no white space. The line
as `docs/RELEASING.md` has it at the commit, whole, with the commit's id in the place of
`<commit>`; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach d38bd3855bbca4e7c9ed3f59bad3b7c01c3753d8 && export CARGO_TARGET_DIR="$(mktemp -d)" &&
        export FACTORY_RUNTIME_COMMIT="$(git rev-parse --verify HEAD)" &&
        unset FACTORY_RUNTIME_REPLAY_BASE &&
        export RUSTFLAGS="--remap-path-prefix=$PWD=/factory-runtime --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$CARGO_TARGET_DIR=/factory-runtime/target" &&
        export CFLAGS="-ffile-prefix-map=$PWD=/factory-runtime -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$CARGO_TARGET_DIR=/factory-runtime/target" &&
        cargo build --locked && ./check.sh &&
        objcopy --strip-debug --remove-section=.note.gnu.build-id "$CARGO_TARGET_DIR/debug/factory-runtime" "$CARGO_TARGET_DIR/factory-runtime.stripped" &&
        sha256sum <"$CARGO_TARGET_DIR/factory-runtime.stripped"

A reader keeps the line's standard output and standard error together, in one log, and compares
the line's status, 0; the last line of `./check.sh`; the counts, summed as under `Commands`; the
named cases' lines, each ending in `ok`; and, on this record's platform with its two compilers, the
64 hex digits that the last command prints with the sum under `Run`. On another platform, or with
another `rustc` or `cc`, the sum may differ, and the statuses and the counts are what a reader
compares.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- A move between two releases. The line's bare `./check.sh` took the commit's first parent,
  195b5a99c3b207af90d2db0fca1e27e1a16aa3a3, as its earlier build. The two commits have the same
  `src` and differ in the package's version, `0.2.0` and `0.2.1`, with its line of the lock file. So
  the run's two-build cases show the harness alone.
- A second run. This record and the clean checkout's record state one run, so their agreement shows
  a true restatement, and it shows neither a second party's result nor a second build's sum.
- The three pauses of the database: `outage::a_stall_of_the_database_over_a_working_applier_completes_once`,
  `outage::a_stall_of_the_database_over_a_working_install_completes_once` and
  `outage::a_stall_of_the_database_over_a_working_read_completes_once`. Each returned at once among
  the 202, and `./check.sh` runs them in no other step.
- The part of `allocation::a_read_of_the_allocation_leaves_an_earlier_build_s_worker_at_work` for an
  earlier build without the allocation's read-out: the parent commit gives it, so the case ended
  ahead of that part, as it is written to, and counts among the 202 passed.
- A run on another platform or with other compilers: the run is of Linux on aarch64.
- That a reader's sum is equal. The record states no assembler, linker or C library and no
  setting of Cargo outside the line, and a sum that differs shows by itself no other tree.
- What a reader cannot run again: the platform of this run and that its clone was anonymous rest on
  this record and on the clean checkout's record alone.
- How often a test passes: each command ran once.
- A live target: the stack's cases ran against the local stack that `./check.sh` starts.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
