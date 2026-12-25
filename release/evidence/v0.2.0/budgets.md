# The budget's runs of v0.2.0

## Release

factory-runtime v0.2.0, the tag `v0.2.0`.

## Run

One run each of the workload's scenarios `load` and `idle`, by the definitions of
`docs/PERFORMANCE.md`:

- The commit: be960974a0460be2aede583bb8191eed49fefda1. It is the release's commit: the tag `v0.2.0`
  names it.
- The clones: one for each command, made with no credential and checked out detached by the commit's
  id, each with a new, empty target directory and a new, empty cache of `./check.sh`.
- The platform: Linux, aarch64, 16 cores, the count of cores for which the budget holds. Beside
  the two runs the host ran short reads of their logs alone.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 19.0.

## Commands

Each command ran once, in this order, each run of `./bench.sh` behind `timeout 40m`, inside which
it ended. A clone and a checkout ran ahead of each, and their own statuses were not written down:
behind each run the clone's `HEAD` read as the commit under `Run`.

| Command | Status | Counts |
|---|---|---|
| `./bench.sh` | 0 | plain tests: 1241 passed, 0 failed, 197 ignored |
| `./bench.sh --scenario idle` | 0 | plain tests: 1241 passed, 0 failed, 197 ignored |

`./bench.sh` runs by `./check.sh`, whose three plain checks come ahead of the workload; the
counts are sums over cargo's lines `test result:` in each run's output, and the 197 tests that a
plain run ignored are the stack's cases, which `./bench.sh` does not run.

Each run made 5 runs of its scenario on one stack, one behind the other. In `load` each of the 5
started 60 updates: 300 completed, 0 failed and 0 timed out. In `idle` each started 1: 5
completed, 0 failed and 0 timed out.

The report prints each figure with its least, median and greatest over its 5 runs and judges none.
The budget's lines, read by this record's author: `within` where the greatest stands at or under
the line's working value, and `over` where a run stands above it.

- From `./bench.sh`:
  - end-to-end latency, p95: within;
  - queue delay, p95: within;
  - updates `failed` and updates `timed out`: within, each;
  - CPU time for each verified completion: the worker's, the server's and the database's within,
    each;
  - peak memory: the worker's, the server's and the database's within, each.
- From `./bench.sh --scenario idle`:
  - CPU time over the idle window: the worker's, the server's and the database's within, each;
  - updates `failed` and `timed out`, and the three peaks of memory: within, each.
- Recovery, the first workflow task and the last result behind a worker's kill: not measured, since
  neither command runs that scenario.

No line that the two commands measure reads over.

The two reports, with every figure, stand in the body of pull request 361 of this repository, which
lays this record, under "The two workload reports":
https://github.com/ahrav/factory-runtime/pull/361

## Run it again

A reader needs the README's prerequisites, no credential and an idle host; `<dir>` is a new
directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach be960974a0460be2aede583bb8191eed49fefda1 &&
        ./bench.sh && ./bench.sh --scenario idle

A reader compares each status; the counts, of tests and of updates; and, on a host of 16 cores,
each figure of its own two reports with the budget's lines in `docs/PERFORMANCE.md` at the commit.
On another shape of host the budget states no value, and the statuses and the counts are what a
reader compares.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- The budget's recovery line: `./bench.sh --scenario recovery` alone measures it, and it is no part
  of this record.
- A comparison with v0.1.0: that release's tree holds no workload. In the record of v0.1.0, which
  ran at a later commit of `main`, the worker's CPU time for each verified completion read over.
  These runs compare no other commit, so this record shows no cause of the change.
- A capacity, or a rate above the reference rate: the runs hold for the reference workload alone.
- That another run reads each line the same: each command ran once, on one host, Linux on
  aarch64, and a figure near its line can read on either side of it.
- What a reader cannot run again: the platform of the runs, that their clones were anonymous and
  their own figures rest on this record and on the body it names.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
