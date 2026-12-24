# Releasing

How a release of factory-runtime is cut and checked: its steps and its checks alone. A release
grants no use: an adopting factory's own check decides each use of the runtime, and every result
file reads `live_adoption` as `pending`. Nothing that builds or checks the runtime runs on a
release of it.

## What a release holds

A release holds, by path, at its tag:

- the source of the tree;
- `README.md`, the contract's document `docs/contract/v0.md`, this document and
  `docs/VERSIONS.md`;
- `./check.sh` and the three plain checks that the README names;
- the manifest `release/contract-release.json`;
- the license, `LICENSE`;
- its notes, `release/notes/v<version>.md`;
- from the cut after v0.1.0, its records, `release/evidence/v<version>/`, as "The records" has
  them.

`cargo test --locked --test release` holds that each file this list names by its path, the records
aside, stands, the notes at the package's version among them. It asks no cut for records: it holds
each directory of records that stands to its table, and each record that `docs/ADOPTION.md` names
to a row.

## The records

A record is a statement written for publication from a run of one kind of evidence, one Markdown
file a kind under `release/evidence/v<version>/`, with five headings, each a line `## <heading>`:
`Release`, the version, as the first word under it that begins with a digit, a leading `v` aside;
`Run`, the full id of the commit the commands ran at, as the first full commit id under it,
whether that is the release's commit, and the platform (a line `The platform:` whose first two
words are the row's `platform`, then the cores, the first line of `rustc --version` and of
`cc --version`, and the database's version); `Commands`, each command with its status and its
counts in the form below, and the cases by name that the kind rests on; `Run it again`, the
command from an
anonymous clone at that commit, on the README's prerequisites at the commit the record names, and
what a reader compares; and `What this record does not show`. A release's records name their
database's major, which can be another than the one that `main` asks for today. A record holds no
output as it was printed, no name of a host, an
account or a session, no path under a home or a temporary directory, and no measured figure. It
holds no NUL byte, since the reader's check reads a record through the shell, which drops one. The
table beside the records, `records.tsv`, has the columns that `docs/ADOPTION.md` states, and a
row's kind is one of the five kinds whose records this repository writes, each with the name of
its record: local checks, `checks.md`; recovery, `recovery.md`; rollback, `rollback.md`; budgets,
`budgets.md`; and rollback rehearsal, `rehearsal.md`. The test holds each row's kind with its
record's name, its version, commit and record, the headings, the version and the commit first in
the record, the platform and the table of `Commands` in the forms below, the absolute paths
whose parts hold `home`, `Users`, `root` or `tmp` in the record and in the table, that each other
file of the directory is a record a row names, and that the row of each row's kind in
`docs/ADOPTION.md`, for the version its table of kinds names, names that record's path; the
author and the second party read each record for any other path of the run's host.

A row's `platform` is the two words that `uname -s` and `uname -m` print on the run's host, one
space between: `Linux aarch64` for Linux on arm64 and `Linux x86_64` for Linux on amd64, as the
README, the notes and `docs/VERSIONS.md` name the two platforms. Under `Commands` every record
gives the commands of its run in one table, in no fenced block, whose first line is
`| Command | Status | Counts |` and second `|---|---|---|`, then a row a command of three cells:
the command; its status as a bare number; and its counts, summed over cargo's lines
`test result:` of each step, on one line in one order, groups `<what>: <n> passed, <n> failed`,
with `, <n> ignored` where the step counts
ignored tests, between `; `, or empty for a command that counts none. A status that is not of
this run, as of a restated record or of a case's subject, stands outside that table, which ends
at a blank line or the section's end, and no other line of the section begins with `|`. A record
of a run that failed is a true record, and a reader takes it as the kind's failure.

A reader sums the counts of one run from that run's own log, the standard output and the standard
error kept together, in the form of a row's cell, by:

    awk 'BEGIN { s = 0 } /^check.sh: the (ignored tests|command .*) on / { s = 1 }
        /^check.sh: the outage.s case alone on the stack/ { s = 2 }
        /test result:/ { p[s] += $4; f[s] += $6; i[s] += $8 }
        END { printf "plain tests: %d passed, %d failed, %d ignored", p[0], f[0], i[0]
            if (p[1] + f[1]) printf "; stack cases: %d passed, %d failed", p[1], f[1]
            if (s == 2) printf "; the outage\047s case alone: %d passed, %d failed", p[2], f[2]
            print "" }' <log>

Its one line is the cell of a run that passed as the record's did: with that line in the place of
`<line>`, `grep -F "| <line> |" <record>` prints each row of the record that states those counts,
which the reader holds to the row of the command it ran, and ends above status 0 where none does.
Where a record's line chains two runs, as that of the record of rollback of v0.1.0 does, a reader
runs each command by itself and keeps a log for each.

A reader's run again shows the kind where it ends at status 0 and the lines of the cases that the
record names end in `ok`. A reader runs a record's command at most 3 times. A run that ends above
status 0 ahead of those lines, or by another case, as a whole run of `./check.sh` at a commit of
v0.1.0's records can by a timed stack case that the record does not name, shows nothing of the kind
and counts as one of the three: the
reader reads which case failed, and runs the command again while one of the three is left. A run in
which a named case fails is the kind's failure for that reader.

### Each kind's command

Each of the five kinds has one command, which runs in an anonymous clone at the commit the record
names and ends by the kind's own cases:

- **Local checks:** the clean checkout's line of "Behind the landing", step 1, whole, in one run.
  The line's status decides it. The record names the whole-run case,
  `the_whole_run_completes_behind_the_owners_one_answer`.
- **Recovery:** the same line, from the same run. The line's status decides it with the kind's three
  stack cases, which the record names:
  `the_successor_completes_inside_the_deadline_where_the_lead_stopped`,
  `a_late_worker_finds_the_duty_handed_off_and_the_deadline_from_the_start` and
  `a_worker_stopped_over_an_open_application_ends_behind_it_and_the_update_completes`.
- **Rollback:** the replay's case with the earlier release as its base. That case decides it, and
  the record names it:

      FACTORY_RUNTIME_REPLAY_BASE=v<earlier version> ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output replay::an_update_ends_under_the_other_build_with_its_history_replayed

- **Rollback rehearsal:** the same form with the rehearsal's case, which decides it and which the
  record names:

      FACTORY_RUNTIME_REPLAY_BASE=v<earlier version> ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once

- **Budgets:** `./bench.sh` and `./bench.sh --scenario idle`, one run each on a host of 16 cores.
  Both statuses decide it. Neither reads a line of the budget of
  [docs/PERFORMANCE.md](PERFORMANCE.md), so a reader decides each line against it, and the record
  reads each by its name as within or over. It names each line that the two commands do not measure,
  as the recovery's, as not measured.

The base of a release's records of rollback and of rollback rehearsal is the release before it,
also where a break of replay is declared between the two. Across such a break the record states its
case's failure at the command's status and names the break, and the record of rollback holds one
line more, outside the table that decides its status: the replay's case over the release's commit
and that commit's first parent, each by its id, with the status of that run, in words that it
crosses no release and that the reader's check does not count it. With no base named the same words
run the case on the head alone, cross nothing and end at status 0, so the record's command names
the base. The same holds at a commit whose `check.sh` stands ahead of issue 262, which passes over
the base for a command given. So a run of either command counts for the pair, at whatever status,
only where its output holds the stage's line `the earlier build of <commit>, beside HEAD` with the
earlier release's commit and, behind it, the line of the named case, `ok` or `FAILED`. A record
whose command builds an earlier commit states that stage's line with the commit's full id.

With a command given, the counts of the plain tests stand ahead of the line that begins
`check.sh: the command`, and the command's own behind it; the sum above gives the second as stack
cases, and no such group where the command counts none, as `./bench.sh`'s does.

## The status

A tag's tree states what was run at its commit and never what became of the release later. What
the project states of a release today stands on `main`, in `release/status.tsv`, and a reader
reads it at `main` as a new fetch shows it, never in the tree it pinned. The table is
tab-separated under a first line of its column names, a row a statement:

- `version` and `commit`: the release's version, whose notes stand under `release/notes/`, and
  the full id of the commit its tag names, 40 lower-case hex digits;
- `subject`: `release`, or one of the five kinds of "The records", for that release's record of
  the kind;
- `state`: `current` or `withdrawn`;
- `issues`: each as `issue <number>`, with a comma and a space between two: in a withdrawn row
  the one issue that holds the reason, in a current row the issues that state a limit of the
  release, or `-` where none does.

A version has at most one row for a subject, and a release with no row reads as missing. A row of
a kind only withdraws that kind's record, at the commit of its release's row, which stays as it
is. A withdrawn row is never taken out and never made `current` again: what repairs a withdrawn
release is a new release, and what repairs a withdrawn record is a new record in a new release.
`cargo test --locked --test release` holds the form of the table that stands, and passes where
none does, as at a tag's tree. A reader's check reads `missing` where any row has not five filled
cells, a version of digits and dots, a full commit id, a subject of this list with a state that it
takes, and for a kind a row of its release at its commit: a withdrawal misspelled there would name
no record. A withdrawn row stays by the maintainers' act: each change of the table runs the command
of "The withdrawal" ahead of its landing, and `cargo test --locked --test status_check` holds that
command; a read of one view cannot see a row that came back. No two releases have one commit, so
two rows of `release` that name one break the form too.

`current` says that the project has not withdrawn the release. It names no day until which that
stands, and how old a release's evidence may be is the reader's to judge. A reader that holds
evidence to an age takes the two instants of a kind's window in seconds, at the top of a full clone,
with the commit that the check printed as `view:`, and the commit and the record that the kind's
row of `records.tsv` names there:

    git --no-replace-objects log -1 --format=%ct <the row's commit>
    git --no-replace-objects log -1 --first-parent --format=%ct <the view> -- \
        release/evidence/v<version>/<record>

By the dates that the two commits state, the first is the instant its run is no older than, and the
second the one it is no younger than; where the landing is dated ahead of the commit, they bound no
run. A later change of the record's words moves the second and never the first, so an age is held
to the first.

**The withdrawal.** A change on `main` that does nothing else sets the release's row to
`withdrawn`, or adds a kind's row, with the issue that holds the reason. The tag stays where it
is, and the release's text on the review host names the issue. Ahead of the landing of each change
of the table, this one or a release's row, this command runs at the change's head:

    test "$(git remote get-url origin)" = https://github.com/ahrav/factory-runtime &&
        git fetch origin +refs/heads/main:refs/remotes/origin/main && sh release/withdrawals.sh

Its first `test` is the tag's, of "Behind the landing", step 2, which says how an `origin` spelled
otherwise is set. It prints each row that `main` as fetched reads `withdrawn` and that the head's
table does not hold byte for byte, as where a merge brought the row back to `current`, and ends at
status 0 only where it compared the two and there is none. Where it prints one, the change takes
`main` in with that row as `main` holds it and the command runs again, as where `main` moved since.

**A withdrawal's day.** The table types no day. The check prints the table's landing, the commit
on `main`'s first-parent line that last changed the table, with its committer's date: a row that
reads `withdrawn` was withdrawn no later than that. A later change of another row moves that
landing; a row's own day stands in the table's history and in its issue.

**A reader's check**, in a full clone of the repository behind a fetch:

    sh release/status.sh [--ref <ref>] [--platform '<kernel> <arch>'] <version> <commit> [<kind>]...

where `<version>` and `<commit>` are the reader's pin and each `<kind>` is one of the five kinds
whose records this repository writes, of those its use rests on. The script stands in `main`'s
tree: in a checkout of a pin whose tree holds none, as that of v0.1.0, a reader takes its copy with

    copy=$(mktemp) && git show refs/remotes/origin/main:release/status.sh >"$copy" &&
        sh "$copy" <version> <commit> [<kind>]...

which writes over no file of the reader's and runs nothing where the copy fails, since `sh` ends
an empty file at status 0; its own read of the copy comes ahead of the `sh`. The check takes the
five kinds alone: a factory holds the
kinds that it supplies to its own records, a kind left out of the call is not met by that, and
any other word, `target compatibility` among them, of which this repository writes no record yet,
ends the call at status 2. It needs `sh`, `git`, `awk` and `sed`. It reads the clone's annotated
tag and, at one view, the commit at `refs/remotes/origin/main` or at `--ref`, the table, the
release's `records.tsv` and the records of the kinds asked for, and it reads no working tree and
no clock. `--platform` is the reader's target, spelled as "The records" gives a row's `platform`,
and is compared byte for byte with the `platform` of the row of each kind asked for; with no kind
it is compared with no record, and a line `platform:` says so. The check reads the repository that
git names for the reader's directory, as the reader's git is configured, and takes no replacement
object. A full ref name, one that begins with `refs/`, is read exactly, and a short one as the
remote-tracking branch of that name alone, `origin/main` as `refs/remotes/origin/main`. No check
runs in a clone that git calls shallow, also where the fetched history is the whole
history: a shallow clone's history ends at the commits that were fetched, and the commit at that
end would read as each file's landing. The check ends at status 2, and
`git fetch --unshallow` makes the clone full. Git older than 2.15 does not say whether a clone is
shallow, and the check ends at status 2 there as well. So it does where the clone's grafts file, the
one that `git rev-parse --git-path info/grafts` names, holds a line: a graft gives a commit other
parents, and a landing would be read along them.
The check prints, each instant as the committer's date
in UTC with the committer:

- `view:`, the commit it read, and `release:`, where the tag names the pinned commit;
- `status:`, where the release's row reads `current`: the row's issues, where it has any, and the
  table's landing;
- a line for each kind asked for: its record's path and platform, and the window of the record's
  run, no older than the commit its row names and no younger than the record's landing, or, where
  the landing is dated ahead of that commit, that the two dates bound no run;
- `platform:`, where a target is given and no kind: that it is compared with no record;
- `fault: <word>: <what was read>` for each fault, where the word is `missing`, `withdrawn`,
  `mismatched` or `failed`;
- `result:` last: `current` at status 0, or each fault's word once at status 1. At status 2 no
  check ran, and one line on the standard error says why.

The instants are the dates that the commits themselves state, and they bound nothing where a
committer's clock was wrong or a date was set by hand; no status rests on one.

A record counts as made at the pinned commit where its commit is that one, or where it is an
ancestor of it and the two trees differ by files under `release/evidence/v<version>/` alone, as
step 6 of "The cut" lays the records of a release after v0.1.0. A record of v0.1.0 made at a later
commit of `main` reads `mismatched`, and its own words say at which commit it was made; a release
cut by step 6 has each of its records at its commit in this sense.

A record reads `failed` where a row of its table under `Commands` states a status other than a
bare number whose value is 0, as `0` or `00`, with one fault for each such row that names the
command and prints the status as it stands. A row inside a fenced block reads as any other. A
record with no such table states no status to the check.

The check grants no use and changes nothing, and nothing that builds the runtime runs it or reads
the table. `cargo test --locked --test status_check` holds its status and its last line for each
fault, on repositories that the test makes. A reader runs a copy of the script that it has read,
since the copy at `main`'s head changes with a landing.

**What the check does not decide:** whether a record is true, a status that stands outside a
record's table, a line that a record reads as over its budget, whether the clone is fresh, whether
a committer's name and date are honest, and any use. A reader trusts the review host's refs and
its own record of its pin, since nothing is signed by the project: the tag's object carries no
signature, and a merge made on the review host carries that host's own signature and date, which
is no word of the project.

## Two numbers

- The package's version, in `Cargo.toml`, names a release: `<version>`, such as `0.1.0`, the tag
  `v<version>` and the notes `release/notes/v<version>.md`. It is also the build id that a worker
  registers, so each release changes that id: the version alone, or `<version>+<commit>` where the
  build's environment held the commit in `FACTORY_RUNTIME_COMMIT`. The program reads that variable
  at compile time, and no build calls Git: whoever builds sets it. `factory-runtime --version` and
  the worker's line at its start name the same.
- The contract's version names what the request and result files hold: their `version`, 0,
  which `docs/contract/v0.md` states.

Neither number promises anything of the library's Rust items.

## The manifest

`release/contract-release.json` is one JSON object with exactly six members:

- `contract_version`: the contract's version as a string, `"0"`; it equals the `version` of each
  request under `request/accepted` of the directory that `fixtures` names.
- `contract`: the contract's document, `docs/contract/v0.md`.
- `fixtures`: `docs/contract/v0`, the request, result and limits' files that the format tests
  hold to the readers and the writer, each read as its place says, the record's read-outs under
  `record` that `tests/read_out.rs` holds to their scripted courses and to part 11's tables, and
  the `README.md` that says how a reader of another party is held to them.
- `reference_client`: `examples/dashboard-update`, the applier and the verifier that the three
  commands drive in the README's script and in the whole-run stack case.
- `conformance_tests`: `tests/formats.rs`, which holds the request and the result files.
- `build`: an object of exactly two members, `path`, which is `Cargo.lock`, and `sha256`, that
  file's SHA-256 sum as 64 lower-case hex digits.

Each of the four paths `contract`, `fixtures`, `reference_client` and `conformance_tests` is
relative to the tree's top directory and made of plain parts: it has no leading `/`, no empty
part, and no part `.` or `..`, at its start or anywhere else. It names a regular file, or a
directory that holds a regular file, inside the tree. The sum is the lock file's, an input of the
build and no sum of a binary: `Cargo.lock`'s pins and `rust-toolchain.toml` beside it are the
pinned Rust build. `Cargo.toml` ends with an empty `[workspace]`
table, which makes the package its own workspace root, so that a `--locked` command reads the
tree's own `Cargo.lock` also in a checkout that stands inside another Cargo workspace.

`cargo test --locked --test release` holds, wherever `cargo test` runs and with no stack, the
manifest's members, each path to the rule above, `contract_version` to the accepted requests'
`version`, and the sum to `Cargo.lock` as the program `sha256sum` reads it. It prints that sum,
which is the one to write: a failing run shows it in its output, and a passing run shows it under
`cargo test --locked --test release -- --show-output`. A reviewer reads each path's value against
this list.

**The lock rule.** A pull request that changes `Cargo.lock` changes `build.sha256` in the same
change. The test fails on a sum left behind.

**The contract rule.** A pull request that changes what a file of `version` 0 holds, or what a
command of the contract does, changes `docs/contract/v0.md` in the same change, and the notes of
the release that carries it name the change.

## The cut

One pull request cuts a release, on `main`:

1. The version: `version` in `Cargo.toml` takes the release's number. The pin at the head of
   `adapter/workshop.sh` takes the release's tag, `RELEASE`, and its contract's version, `CONTRACT`,
   with the names of that release in `adapter/example/profile.json`, `adapter/README.md` and
   `tests/adapter.rs`, and the adapter's own `VERSION` moves where the adapter changed since the
   last release. In the cases the release of the profile that passes moves, and the whole expected
   line of `version`; the releases that they refuse stay others than the pin. `./check.sh` at the
   cut's head then runs the adapter's cases on that tree's build.
   At a release whose binary states its version, the cut adds the binary's own word to the pin's
   check, beside the sum, and the cases' stand-ins for the runtime print that word.
2. The lock file's line: `cargo update --workspace` moves the package's one line of `Cargo.lock`.
   Until it runs, a command with `--locked` ends above status 0.
3. The manifest's sum: `cargo test --locked --test release` fails on the sum left behind and
   shows in its output the sum to write in `build.sha256`; behind the edit it passes, and
   `cargo test --locked --test release -- --show-output` shows the sum on a passing run.
4. The notes, `release/notes/v<version>.md`, as the section below has them, and the README's
   section "Releases", which names the release's version, its tag and its notes. The notes' list
   of open issues is read against the tracker as the last act ahead of the tag, and a pull
   request that closes an issue the notes name changes the notes in the same change, ahead of the
   tag: a tagged release's notes stay as released, and a later release's notes take a later
   change.
5. The author's run at the pull request's head ahead of the records: the commit, the platform,
   the three plain checks and `./check.sh`, each with its status and its counts (tests passed and
   ignored, stack cases run), in the pull request's body.
6. The records, from the cut after v0.1.0, whose own records are written on `main` behind its
   tag. Once the branch holds `main`'s head with the version, the notes and the manifest,
   each kind's command runs at that head from an anonymous clone, for local checks and recovery
   the clean checkout's line of "Behind the landing", step 1, whole, and the records of "The
   records" are the branch's last commit, which changes files under `release/evidence/v<version>/`
   alone. Where `main` moves under the cut, the branch
   takes it in, the author's run of step 5 and each kind's command run again at the new head, and
   the records are written again ahead of the landing.
   A kind whose command that head's tree does not hold has no record in the cut: its record and
   its row are written on `main` behind the landing, and the record names the later commit of
   `main` it ran at and says that this is not the release's commit.
   The cut leaves `docs/ADOPTION.md` as it stands; a change of its own behind the landing brings
   that document to the new release's records.
7. A second party's run of the same checks at the pull request's head, recorded on the pull
   request. The author's run and the records' runs are at the commit the records name, the second
   party's at the head above it, and the two trees differ by files under
   `release/evidence/v<version>/` alone. The author also runs the checks of step 5 again at the
   pull request's head, in its body, so that a merge reads the author's run, the second party's
   and each hosted check at the one commit id it lands.
8. The landing, by a merge commit, so that the commit the records name stands in `main`'s history
   below the landing; a squash or a rebase leaves it out of that history.

**The notes** hold what the release holds by path; each change of a file under `version` 0 since
the last tag, as part 1 of the contract asks; what was not run; where the figures of its
performance stand, a pull request's body or the release's text on the review host, or "not
measured at this revision" with the pull request that brings the first baseline; each condition
of a release that its capability does not meet, with what brings it; what else is no part of
it; the issues that stand open and concern the released code; the versions and licenses, by
`docs/VERSIONS.md`; the license; and that a release grants no use. They hold no count, no
measured figure and no commit id: no file can state a run at the commit that holds it. The runs
stand in the release's records, which name the commit below their own, in the record of the clean
checkout and in the release's text on the review host.

## Behind the landing

A maintainer makes these acts in this order. The pull request that cuts the release creates no
tag and no release.

1. **The clean checkout.** A party that wrote none of the release clones the repository with no
   credential, checks the landed commit out by its id, and runs the README's prerequisites, the
   documented build as `cargo build --locked`, and `./check.sh`. Its record, on the release's
   issue, states the commit, the platform, the first line of `rustc --version` and of
   `cc --version`, each command, its status and its counts: tests passed and ignored, and stack
   cases run, the whole-run stack case
   `the_whole_run_completes_behind_the_owners_one_answer` among them, and the binary's sha256, the
   64 hex digits that the line's last command prints. Its build and its check:

       git clone https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
           git checkout --detach <commit> && export CARGO_TARGET_DIR="$(mktemp -d)" &&
           export FACTORY_RUNTIME_COMMIT="$(git rev-parse --verify HEAD)" &&
           export RUSTFLAGS="--remap-path-prefix=$PWD=/factory-runtime --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$CARGO_TARGET_DIR=/factory-runtime/target" &&
           export CFLAGS="-ffile-prefix-map=$PWD=/factory-runtime -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$CARGO_TARGET_DIR=/factory-runtime/target" &&
           cargo build --locked && ./check.sh &&
           objcopy --strip-debug --remove-section=.note.gnu.build-id "$CARGO_TARGET_DIR/debug/factory-runtime" "$CARGO_TARGET_DIR/factory-runtime.stripped" &&
           sha256sum <"$CARGO_TARGET_DIR/factory-runtime.stripped"

   The line needs `objcopy` of GNU binutils, and a path of the clone, of the cargo home and of the
   target directory with no white space, since Cargo splits `RUSTFLAGS` and the C build splits
   `CFLAGS` at it.

   The variable `FACTORY_RUNTIME_COMMIT` gives the build the release's commit, by its full id, so
   the release's sum is of a build that names it: `cargo build` and the builds of `./check.sh` in
   the same target directory read the one value, and a build with another value or with none has
   another sum.

   The binary holds the paths of its tree, of the cargo home and of the target directory, and
   `mktemp -d` names the third anew at every run: `RUSTFLAGS` maps the three to fixed names for
   the Rust compiler and `CFLAGS` for the C compiler. The sum is of the binary without its debug
   sections, where the assembly of one dependency keeps the cargo home's path, and without its
   build id, which the linker computes over them.

   Each build and test of this section names a new, empty target directory, so that Cargo runs
   binaries built from the cloned source. From the cut after v0.1.0, where `<commit>` is the
   landing's merge commit, the same clone first holds that the cut's table stands with a row, the
   hold's first command:

       awk 'NR > 1 { rows++ } END { exit !rows }' release/evidence/v<version>/records.tsv

   which ends at status 0 only where the table stands and holds a line behind its first. It then
   holds the records to `<commit>` ahead of the tag, once for each commit that a row of the cut's
   table names, as `<the commit the records name>`:

       git merge-base --is-ancestor <the commit the records name> <commit> &&
           git merge-base --is-ancestor <commit> origin/main &&
           git diff --name-only --no-renames <the commit the records name> <commit> |
           awk -v dir='release/evidence/v<version>/' 'index($0, dir) != 1 { bad = 1 } END { exit bad || NR == 0 }'

   It ends at status 0 only where the commit the records name is an ancestor of `<commit>`,
   `<commit>` is an ancestor of `main` as the clone fetched it, and the diff of paths prints at
   least one path and every path under `release/evidence/v<version>/`: the same commit on both
   sides prints none and fails. The tag of step 2 is made only behind a run that passed and, from
   the cut after v0.1.0, a status 0 of the hold's first command and of the hold for each commit.
   A run that fails is repaired on `main` and repeated at the repaired commit. From the cut after
   v0.1.0, where the run or the hold fails,
   the repair lands on `main`; the records are written again at the repaired head and land by
   steps 6 to 8 of the cut; the clean checkout runs again at that landing, the hold runs at it,
   and the tag takes that landing.
2. **The tag.** The annotated tag at the commit that the clean checkout's record that passed
   names, made only where the id names that commit, and pushed only where it was made:

       test "$(git remote get-url origin)" = https://github.com/ahrav/factory-runtime &&
           test "$(git rev-parse --verify '<commit>^{commit}')" = <record> &&
           test "$(git show '<commit>:Cargo.toml' | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1)" = <version> &&
           git tag -a v<version> <commit> -m "factory-runtime v<version>" &&
           git push origin refs/tags/v<version>

   where `<commit>` is the commit the maintainer types and `<record>` the full commit id that the
   clean checkout's record that passed names, copied from it. The comparison comes first, so a
   run whose `<commit>` names no commit or another than the record's leaves no local tag; the
   third `test` holds `<version>` to the package's version at `<commit>`, the first line
   `version = "<number>"` of its `Cargo.toml` as `package_version` of `tests/release.rs` reads
   it, so the tag's name and the test that holds the notes to the version read one number, the
   `[package]` table's while it stands first in the file, as it does in this tree;
   where `git tag -a` refuses, as it does where a tag of that name stands already, nothing is
   pushed. A local tag that was never pushed is removed with `git tag -d v<version>` ahead of a
   retry, and "never moved" binds the pushed tag. The first `test` holds `origin` to the release's
   repository, the one the notes name, so the tag goes to no other remote; an `origin` spelled
   otherwise, as with `.git` at its end, fails it and is set to that name by `git remote set-url`
   ahead of a retry.
3. **The clone of the tag.** One anonymous clone of the tag shows the commit the tag names, which
   is the record's, and the manifest is checked there by `cargo test --locked --test release`; a
   maintainer may hold the same rules by a check of its own as well. Where the clone shows another
   commit, or the manifest's test fails there, no release is made from that tag: the fault is
   recorded on the release's issue, and the repair is a new release. The clone and its checks:

       git clone --branch v<version> https://github.com/ahrav/factory-runtime <dir> && cd <dir> &&
           git checkout --detach 'refs/tags/v<version>^{commit}' &&
           test "$(git rev-parse --verify 'refs/tags/v<version>^{tag}^{commit}')" = <record> &&
           CARGO_TARGET_DIR="$(mktemp -d)" cargo test --locked --test release

   The checkout by the tag's full ref runs the test on the tag's tree, where `--branch` would
   take a branch of the same name.
   A failed `test` shows a tag that names another commit than the record's, and the manifest's
   test runs only behind a passed one, so its failure is a failed run of that test.

4. **The release on the review host**, from the tag that stands, with the notes' text and the
   record's commands, statuses and counts:

       gh release create v<version> -R ahrav/factory-runtime --verify-tag \
           --title "factory-runtime v<version>" --notes-file <file>

   where `<file>` holds the notes' text and the record's runs. `-R` names the release's repository,
   whatever remote the working directory holds, and `--verify-tag` makes nothing where the tag
   does not stand there.

5. **The status.** The change on `main` that brings `docs/ADOPTION.md` to the new release's
   records also adds the release's row to `release/status.tsv`, as "The status" has it: the
   version, the commit the tag names, `release`, `current`, and the issues that state a limit of
   the release or `-`. It also brings the issues of each other current row to what stands then, and
   it runs the command of "The withdrawal" at its head ahead of its landing.
   The cut never adds a row, since its tree stands ahead of the tag that a row states; until the
   row stands on `main`, a reader's check reads the release as missing.

## How a reader checks a release

- The tag `v<version>` names the commit that the clean checkout's record, on the release's issue
  that the notes name, names, as
  `git rev-parse --verify 'refs/tags/v<version>^{tag}^{commit}'` prints it;
  `git rev-parse --verify 'refs/tags/v<version>^{tag}'` prints the id of the annotated tag's own
  object. Each names the tag by its full ref, so neither reads a branch or another ref of that
  name, and each fails where no annotated tag of that name stands.
- The files of "What a release holds", the records aside, stand at that commit:

      ls README.md docs/contract/v0.md docs/RELEASING.md docs/VERSIONS.md check.sh release/contract-release.json LICENSE release/notes/v<version>.md

- At that commit, `cargo test --locked --test release` passes: it holds the manifest and the
  files of "What a release holds", the records aside, and each directory of records that stands,
  run in a new, empty target directory:

      CARGO_TARGET_DIR="$(mktemp -d)" cargo test --locked --test release

- With no toolchain, these lines of `jq` and `sha256sum` hold at that commit the release's eight
  files, each a regular file and no link, the manifest's six members and the two of `build`, the
  lock file's sum, and `contract_version` against the `version` of each accepted request:

      m=release/contract-release.json && s=$(sha256sum <Cargo.lock) &&
          for p in README.md docs/contract/v0.md docs/RELEASING.md docs/VERSIONS.md check.sh "$m" LICENSE release/notes/v<version>.md; do
              test -f "$p" && test ! -h "$p" || echo "$p"; done | awk '{ print } END { exit NR > 0 }' &&
          jq -s -e --arg s "${s%% *}" 'length == 1 and (.[0] | keys == ["build", "conformance_tests", "contract", "contract_version", "fixtures", "reference_client"] and .build == {path: "Cargo.lock", sha256: $s} and (.contract_version | type) == "string" and (.fixtures | type == "string" and . != "" and (explode | all(. > 31)) and (split("/") | all(. != "" and . != "." and . != ".."))))' "$m" &&
          for r in ./"$(jq -r .fixtures "$m")"/request/accepted/*; do
              test -f "$r" && test ! -h "$r" &&
                  jq -s -e --slurpfile m "$m" 'length == 1 and (.[0] | type == "object" and has("version") and (.version | tojson) == $m[0].contract_version)' "$r" >/dev/null || echo "$r"; done | awk '{ print } END { exit NR > 0 }'

  They hold `fixtures` to a relative path of plain parts, with no control character, which the
  shell can drop. They leave to the test a link at a part of that path, at `request` or at
  `request/accepted`, the rest of the
  rule of the four paths (relative, of plain parts, inside the tree, each a regular file or a
  directory that holds one), a hidden entry of `request/accepted`, which
  the glob does not reach, and the rules of the records; an entry there that is no regular file
  fails them, where the test passes over it.
- A reader's build by the line of step 1 of "Behind the landing", on the record's platform and
  with its two compilers, the `rustc` and the `cc` that the record names, has the record's sum.
- From the cut after v0.1.0, `release/evidence/v<version>/records.tsv` stands at the tag's
  commit, and its rows name the commit the records name. For each such commit, the hold of step 1
  of "Behind the landing" ends at status 0 in a clone of the tag, with the tag's commit as
  `<commit>`:

      git merge-base --is-ancestor <the commit the records name> 'v<version>^{commit}' &&
          git merge-base --is-ancestor 'v<version>^{commit}' origin/main &&
          git diff --name-only --no-renames <the commit the records name> 'v<version>^{commit}' |
          awk -v dir='release/evidence/v<version>/' 'index($0, dir) != 1 { bad = 1 } END { exit bad || NR == 0 }'

  The tag of v0.1.0 holds no records: its records are written behind the tag, on `main`. The
  records of local checks and of recovery name the tag's commit; a record whose command the
  release's tree does not hold names the later commit of `main` it ran at and says that this is
  not the release's commit. `docs/ADOPTION.md` gives each kind's record or says that none stands
  yet.

- What the project states of the release today, which no tag's tree can hold: in a full clone
  behind a fetch, `sh release/status.sh <version> <commit> [<kind>]...` ends at status 0 with the
  result `current`, as "The status" has it. A reader that keeps the commit its last check printed
  as `view:` tells an older view by a status above 0 of

      git merge-base --is-ancestor <the last view's commit> <the view>

- A reader reads the tag's copy of a release's notes, which do not change behind their tag. What
  changed since stands in `release/status.tsv` on `main` and in the release's text on the review
  host.
- A tag is made once and never moved. A release that needs a change is a new release, with its
  own number, notes and tag; the old release's row in `release/status.tsv` tells whether it is
  withdrawn.
