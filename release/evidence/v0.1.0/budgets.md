# The budget's runs of v0.1.0

## Release

factory-runtime v0.1.0, the tag `v0.1.0`.

## Run

One run each of the workload's scenarios `load` and `idle`, by the definitions of
`docs/PERFORMANCE.md`. The release's tree holds no workload, so the runs are of a later tree:

- The commit: d02db250bcf01ad2d94ece084b13c55b9a2998bf. It is a commit of `main` behind the tag
  and not the release's commit.
- The clone: made with no credential, reading no git configuration of the user or the system,
  and checked out detached by the commit's id. The runs of `rollback.md` beside this file ran in
  it first.
- The platform: Linux, aarch64, 16 cores, the count of cores for which the budget holds.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 17.12.

## Commands

Each command ran once, in this order, each run of `./bench.sh` behind `timeout 40m`, inside which
it ended:

| Command | Status | Counts |
|---|---|---|
| `git clone` | 0 | |
| `git checkout --detach`, by the commit's id | 0 | |
| `./bench.sh` | 0 | plain tests: 574 passed, 0 failed, 98 ignored |
| `./bench.sh --scenario idle` | 0 | plain tests: 574 passed, 0 failed, 98 ignored |

`./bench.sh` runs by `./check.sh`, whose three plain checks come ahead of the workload; the
counts are sums over cargo's lines `test result:` in each run's output, and the 98 tests that a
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
  - CPU time for each verified completion: the worker's **over** in each of the 5 runs;
    the server's within; the database's within;
  - peak memory: the worker's, the server's and the database's within, each.
- From `./bench.sh --scenario idle`:
  - CPU time over the idle window: the worker's, the server's and the database's within, each;
  - updates `failed` and `timed out`, and the three peaks of memory: within, each.

The two reports, with every figure, stand in the body of pull request 164 of this repository,
under "The three records": https://github.com/ahrav/factory-runtime/pull/164

## Run it again

A reader needs the README's prerequisites, no credential and an idle host; `<dir>` is a new
directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach d02db250bcf01ad2d94ece084b13c55b9a2998bf &&
        ./bench.sh && ./bench.sh --scenario idle

A reader compares each status; the counts, of tests and of updates; and, on a host of 16 cores,
each figure of its own two reports with the budget's lines in `docs/PERFORMANCE.md` at the commit.
On another shape of host the budget states no value, and the statuses and the counts are what a
reader compares.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- The budget's recovery line, the two times behind a worker's kill: `./bench.sh --scenario
  recovery` alone measures it, and it is no part of this record.
- Why the worker's CPU time stands over its line, and since which commit: the runs compare no
  other commit.
- The performance of v0.1.0: its tree holds no workload, and the runtime measured is the later
  commit's.
- A capacity, or a rate above the reference rate: the runs hold for the reference workload alone.
- That another run reads each line the same: each command ran once, on one host, Linux on
  aarch64, and a figure near its line can read on either side of it.
- That a run at the commit passes each plain test. Neither run recorded here failed
  `a_failure_prints_at_most_16384_bytes_of_a_log_cut_behind_the_mask` of `tests/one_command.rs`,
  a plain test; the commit can fail it by chance, and a run that fails there runs no stack case.
  The commit 2b47defa1b55b2f3ef06f92beddd700da262fd24 of `main` repairs it.
- What a reader cannot run again: the platform of the runs, that their clone was anonymous and
  their own figures rest on this record and on the body it names.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
