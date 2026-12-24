# The local checks of v0.1.0

## Release

factory-runtime v0.1.0, the tag `v0.1.0`.

## Run

One run of the clean checkout's line of `docs/RELEASING.md`:

- The commit: 521b75be2114ac6b7b60acac5163492b9ddc075e. It is the release's commit: the tag
  `v0.1.0` names it, as `git rev-parse --verify 'refs/tags/v0.1.0^{tag}^{commit}'` printed it in
  the run's clone.
- The clone: made with no credential, reading no git configuration of the user or the system
  and no credential helper, and checked out detached by the commit's id.
- The platform: Linux, aarch64, 16 cores.
- `rustc --version`, first line: rustc 1.99.0 (b940084d7 2026-09-28)
- `cc --version`, first line: cc (GCC) 11.5.0 20240719 (Red Hat 11.5.0-5)
- The database: PostgreSQL 17.12.
- The binary's sha256, the 64 hex digits that the line's last command printed:
  850259c566f537ce45cd996a83dcc8c51198ae827999134326858a061bd4e00f

## Commands

The line of "Behind the landing", step 1, as the document has it at the commit, ran once: the
clone first, in which the tag's `rev-parse` and the checkout then ran and whose own status was
not written down, then the rest in one shell, each command gated on the one ahead of it;
`./check.sh` ran behind `timeout 40m`, ended inside that bound, and printed the last line
`check.sh: passed`.

| Command | Status | Counts |
|---|---|---|
| `git checkout --detach`, by the commit's id | 0 | |
| `export CARGO_TARGET_DIR` | 0 | |
| `export RUSTFLAGS` | 0 | |
| `export CFLAGS` | 0 | |
| `cargo build --locked` | 0 | |
| `./check.sh` | 0 | plain tests: 247 passed, 0 failed, 52 ignored; stack cases: 52 passed, 0 failed |
| `objcopy`, as the line has it | 0 | |
| `sha256sum`, as the line has it | 0 | |

The counts are sums over cargo's lines `test result:` in the output of `./check.sh`, its
standard output and its standard error kept together in one log, since its lines `check.sh:` go
to the standard error: the plain tests' ahead of its line that begins
`check.sh: the ignored tests on`, the stack's cases' behind it. The 52 tests that the plain run
ignored are the stack's cases, so every test of the two runs passed in one of them. By name, the
kind rests on the whole-run stack case `the_whole_run_completes_behind_the_owners_one_answer`,
which passed among the 52.

The clean checkout's record, restated. It stands as a comment on issue 45 of this repository,
https://github.com/ahrav/factory-runtime/issues/45#issuecomment-7925290109, begins "The record
of the clean checkout of the first release", and states the run of a party that wrote none of
the release, made ahead of the tag:

- the commit: the commit under `Run`;
- the platform: Linux, aarch64, with no count of cores; the first lines of `rustc --version` and
  of `cc --version` that stand under `Run`; PostgreSQL 17.12;
- `cargo build --locked`, `./check.sh` with the last line `check.sh: passed`, `objcopy` and
  `sha256sum`: status 0 each;
- plain tests: 247 passed, 0 failed, 52 ignored; stack cases: 52 passed, 0 failed, the whole-run
  case among them;
- the binary's sha256: the 64 hex digits under `Run`;
- the two paths of its build: it names the clone's directory `<dir>` and the target directory
  `<target>` and states the path of neither, so this restatement leaves no path out;
- what this run did not repeat: the manifest's test, `cargo test --locked --test release` in a
  new, empty target directory, at status 0 with 2 passed and 0 failed; `sha256sum Cargo.lock`,
  the manifest's `build.sha256` and the list of the release's eight files at status 0 each, the
  two sums equal; and the README's example once, its script at status 0 and its result
  `completed`, with the status of the separate `./check.sh stack` not recorded.

This run and that record are equal in each status and each count of the commands both ran, and
in the sum.

## Run it again

A reader needs the README's prerequisites and `objcopy` of GNU binutils, no credential, and
paths of the clone, of the cargo home and of the target directory with no white space. The line
as `docs/RELEASING.md` has it at the commit, whole, with the commit's id in the place of
`<commit>`; `<dir>` is a new directory:

    git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
        git checkout --detach 521b75be2114ac6b7b60acac5163492b9ddc075e && export CARGO_TARGET_DIR="$(mktemp -d)" &&
        export RUSTFLAGS="--remap-path-prefix=$PWD=/factory-runtime --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$CARGO_TARGET_DIR=/factory-runtime/target" &&
        export CFLAGS="-ffile-prefix-map=$PWD=/factory-runtime -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$CARGO_TARGET_DIR=/factory-runtime/target" &&
        cargo build --locked && ./check.sh &&
        objcopy --strip-debug --remove-section=.note.gnu.build-id "$CARGO_TARGET_DIR/debug/factory-runtime" "$CARGO_TARGET_DIR/factory-runtime.stripped" &&
        sha256sum <"$CARGO_TARGET_DIR/factory-runtime.stripped"

A reader keeps the line's standard output and standard error together, in one log, and compares
each command's status, 0; the last line of `./check.sh`; the counts, summed as under `Commands`;
and, on this record's platform with its two compilers, the 64 hex digits that the last command
prints with the sum under `Run`. On another platform, or with another `rustc` or `cc`, the sum
may differ, and the statuses and the counts are what a reader compares.
A run that ends above status 0 is read by the rule for a reader's run under "The records" of
`docs/RELEASING.md` on `main`.

## What this record does not show

- A run on another platform or with other compilers. This run and the clean checkout's are of
  Linux on aarch64 with the same two compilers, so their equal sum shows nothing of amd64 or of
  another compiler.
- That a reader's sum is equal. The record states no assembler, linker or C library and no
  setting of Cargo outside the line, and a sum that differs shows by itself no other tree.
- What a reader cannot run again: the platform of this run, that its clone was anonymous and the
  clean checkout's run rest on this record alone; a reader can hold the restatement to the
  comment, and no more.
- How often a test passes: each command ran once.
- A live target: the stack's cases ran against the local stack that `./check.sh` starts.
- A use of the runtime as permitted: an adopting factory's own check decides each use.
- The tag's tree: it holds no record. This file stands on `main`, written behind the tag.
