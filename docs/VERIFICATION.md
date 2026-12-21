# Verification

Each check of this file runs under the one command, `./check.sh`. For each, the section states
what it shows, under which assumptions and bounds, and what it does not establish.

## Replay across two builds

### The stage and the case

Ahead of the ignored tests, `./check.sh` builds a second build of the runtime beside the head:
the commit that `FACTORY_RUNTIME_REPLAY_BASE` names, else HEAD's merge base with
`refs/remotes/origin/main` where that is not HEAD, else `HEAD^1`, the commit the head stands
on. It builds that commit in one directory of its cache, `replay` under `FACTORY_RUNTIME_CACHE`,
under a lock that covers the lay, the build and the copy. The directory holds a target directory
that the stage sets itself, the stage's own copy of the program, `factory-runtime`, and `id`, the
record of the build that ended whole there: one line of the commit's id, the machine (`uname -m`)
and the compiler's version line. Where the record, read as one line from a plain file and
compared whole, is not the build's, or the copy is
missing, the stage removes the record first, then the copy, the worker's program
and the package's own artifacts; it lays the commit's tree by `git archive` in the command's
scratch directory, which the command's teardown removes, so that an archive or an extraction
that a killed command leaves behind writes nothing a later run reads, and builds
`cargo build --locked --bin factory-runtime` by the head's pinned toolchain, with the target and
the build directory both set to that directory. The kernel ends each of the stage's four long
children (`cargo clean`, `git archive`, `tar`, `cargo build`) by SIGKILL when the command's
shell ends, by any signal, since `setpriv --pdeathsig KILL` starts it. Behind the build the
command's shell copies the program from `debug/factory-runtime` to its own copy, under a
temporary name and a rename, and writes the record last. The target directory is a build cache
alone: what a compiler that cargo started, or a caller's build, lays at cargo's output path
behind the copy reaches no test. A `replay/tree` that an earlier revision of the stage laid is left as
it stands. Where the record is the build's and the copy stands and can be started, the build is
kept. Either way the stage copies its copy into the command's scratch directory and hands that
copy to the tests in `FACTORY_RUNTIME_REPLAY_PROGRAM`, so no test holds a path that a later stage
for another commit writes again. The stage prints the commit, a line where the two builds' `src`,
`Cargo.toml` and `Cargo.lock` are equal, and the build's time or that the build is kept.
Its git calls run with replacement refs off (`GIT_NO_REPLACE_OBJECTS`), so no replacement ref
lays another tree under the named commit; the attributes of the caller's clone still apply.

Plain `cargo test` holds the stage on stand-ins of `git` and `cargo`
(`tests/one_command.rs`): in a world that is a repository the tests get a copy, in the scratch
directory, of the program built from the tree of the first parent, the same program where the
build is kept, also with another program at cargo's output path, and the program built anew where
the record stands with no copy, holds one more line's end or names another compiler, and the
variable's commit's program behind another commit's build, from that
commit's tree alone; a commit with no worker's program fails the command and leaves no id and no
program, and the next commit is built anew; each rebuild lays its tree in the scratch directory
and leaves no `tree` and no `tree.tar` in `replay`. The stand-in of cargo keeps an artifact that no file
of the laid tree is newer than, as cargo does, and the stand-in of git archives a tree of an
earlier time, so the tests get the named commit's program only where the stage cleans the
package's artifacts or lays the tree with the time of its laying; it does both, and either
alone is enough. One more test holds the cache's lock itself and shows the stage waiting for it
with no directory made and nothing built, the stand-in of `flock` taking it by flock(2) as
`flock` does. The stage's reading of the
list of mounts is held by a plain test on lists written by hand, and its call by a world whose
copy of the command reads a list the test writes; no test mounts a file system.
One more test kills the command's shell while the stand-in of cargo waits, and holds that the
stand-in ends and the next run builds and keeps its own commit's program.

The case, `replay::an_update_ends_under_the_other_build_with_its_history_replayed` in
`tests/stack/replay.rs`, runs one schedule in four runs side by side, each in a namespace and a
directory of its own: each build alone, and the two crossings, in which the first worker,
`request` and the first answer are one build's and the second worker and answer the other's:

1. A worker starts, and `request` starts an update of the shipped example.
2. Once the owner's instruction stands and the history shows that the workflow completed the
   task that took the end of the instruction's laying, the first build's `answer` sends one answer
   in a third name. The record keeps it out, so it changes no state, and it stands in the history.
3. Once the history ends in a workflow task completed behind that answer, the worker is killed
   by SIGKILL and the update's sticky task queue is reset through the client, so the server hands
   the next task to the workflow's own queue with the whole history.
4. A second worker starts, its build's `answer` sends the owner's answer, and `request` ends
   inside the request's duty deadline from its start, 20 seconds for the shipped request, which
   bounds each wait of the run.

At each poll of the history a run fails at its first failed or timed-out workflow task, and
prints a failed task's cause and message or a timed-out task's kind of timeout, with the
history's rows. Each run shows `request` at status
0; 0 failed and 0 timed-out workflow tasks; the first workflow task behind the stop on the
workflow's own queue, which holds that the second worker replayed the whole history, the first
build's answer in it; each workflow task ahead of the stop completed by the first worker's
process and each behind it by the second's, read from the process id by which the history names
the worker that completed a task; a `completed` result in the owner's name; and the request's
line once in the target. The four results are equal but for the request's id and the run's
directory, and the four histories read equal as lists. With no earlier program the head runs
alone. The case prints each run's programs, and a plain test of its module holds that the
command hands the earlier build's program on in the variable the case reads.

### The list

`tests/stack/list.rs` reads a history as a list: each event's kind, an activity's type, a
signal's name, and a timer's deadline in whole seconds, which is the timer's start-to-fire time
plus the started time of the workflow task whose completion wrote it, less the time of the
history's first event. A timer whose sum is no whole number of seconds, to the nanosecond, fails
the reading with the timer named. The list names no timer by its id or its order and compares no
start-to-fire times: two runs whose tasks start at other moments, and whose start-to-fire times
differ by as much, read one timer equal, and two timers started in the other order read apart.
Its rules are plain tests on rows written by hand, and the reader's on events written by hand.

### Why the pair is the upgrade and the rollback

At a landing the check runs on the combined commit, whose first parent is the base branch. Its
pair is then the build that ran before the landing and the one that runs behind it: an update
that the base's worker started ends under the landing's worker, which is the upgrade, and one
that the landing's worker started ends under the base's, which is the rollback. There the
default gives `HEAD^1` only where the merge base of the landing and the local
`refs/remotes/origin/main` is the landing or its first parent, or the ref does not resolve, and
`FACTORY_RUNTIME_REPLAY_BASE=HEAD^1` names the landing's exact
pair. At a pull request's head the pair is the head and its merge base with
`refs/remotes/origin/main`, so a change in any commit of the branch stands in the pair, where
`HEAD^1` alone pairs the branch's last two commits. The variable names the commit a reader wants
beside the head.

### The engine's rule, and what a contributor keeps

A worker replays a history by running the workflow again over its events, and the engine's
library holds each command the workflow gives against the one the history recorded at its place.
A change stays replayable where it keeps the same commands in the same order for the same events,
where the later build reads every payload an earlier build wrote (the workflow's input, each
activity's result and each message), and where the earlier build reads every payload the later
build writes into a history that the earlier build may carry, as behind a rollback. A contributor
keeps all three, and runs the case on the change's pair.

What fails the case:

- A change of the kind, the name or the order of the commands that the schedule reaches, by
  the list, and where the kind differs at one position also by a failed workflow task in a
  crossing. The engine's library checks a command's kind as it replays it; where it replays a
  timer's start it checks neither the timer's id nor its duration (it checks the id where the
  timer fires), so two timers started in the other order replay with 0 failed tasks, and each is
  read as the other's deadline. The list reads them apart.
- Such a change behind the SDK's patch marker, `patched` on the workflow's context, also fails
  it: the marker lets the later build replay the earlier build's histories, the upgrade, while
  the earlier build, which has no `patched` call at the marker's place, fails the task where it
  meets the marker in the later build's history, the rollback; and in any case the later build's
  list holds the marker and the new commands, which the earlier build's lacks. Until a pull
  request can declare a break of replay (see What waits in the parent specification, issue 37),
  such a change comes to the maintainer.
- A change of a command's attribute that changes a result, by the results, which the case
  compares as well as the lists.

What does not fail it: a change of a command's other attributes that alters neither a list nor
a result, and a change that the schedule does not reach.

### What the case does not establish

- One schedule, crossed at one place, the wait for the answer.
- A first answer that changes no state: the answer that counts is the carrying build's.
- A command's attributes beyond its kind and its name, and a change that the schedule does not
  reach.
- One host, one engine and one database.
- A pair whose two workers do the same shows the harness alone, as the head's own pair does
  where its two commits hold the same `src/`.

### Where the two-build runs do not run

Where `FACTORY_RUNTIME_REPLAY_BASE` is unset or empty and neither HEAD's merge base nor `HEAD^1`
stands in a repository whose top level is the tree, as in an archive or a depth-1 clone, the command
passes over the earlier build with one line, and the case runs the head alone:

    check.sh: the two-build runs did not run: <the reason>

The reasons: `the tree is the top level of no repository` and `HEAD has no first parent in this
clone`. A host with no `git` fails the command at its three checks, ahead of the stage, since
`cargo test` runs git for the test that the tree holds no Python and for the test of the commit
hook; the stage's own check for `git` is a second guard, whose line reads `git is not on the
PATH`, as a pass-over where the variable is unset and as a failure where it is set. The command
fails where the variable names no commit, or is set where the tree is the top level of no
repository; where the tree holds `.git` and git reads no repository there; where `flock` or
`setpriv` is
missing for a build; and where the variable or the default names a commit whose program
`factory-runtime` cannot be built, or is built outside `debug/` of the target directory, as under
a caller's build target. Where the kernel's list of the command's mounts names a mount point at
`replay` or below it, its target directory as well, the stage reads it ahead of a rebuild's first
removal, removes nothing and fails with the line that names the directory.
Where `replay` stands without the stage's mark,
the file `mark` that the stage writes in the directory it makes, the stage names it, removes
nothing and fails.
Where `replay`, `replay/target` or its `debug` is a symbolic link or no plain directory, or
`replay.lock`, `mark` or `id` a link or no plain file, the
stage names it, removes nothing and fails ahead of any open that could wait; so does a commit
whose tree tracks a symbolic link, by the link's name, and a merge base that git fails to compute
for another reason than no common commit, by git's own line.
