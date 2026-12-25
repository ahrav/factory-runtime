# Verification

What each check of the runtime that ties a model to a run of the code shows, under which
assumptions and bounds, and what it does not establish. A proof about a model alone establishes
nothing of the runtime, so each model here is tied to the code by a run.

## A loss of power

**What is recorded and judged.** One stack case,
`power::no_crash_state_of_a_recorded_update_breaks_a_rule` in `tests/stack_update.rs`, runs one
update of the shipped example on the stack of `./check.sh`: the owner answers, and the result is
named in the update's own directory, which stands ahead of the worker. The worker runs under
`strace`, which follows its threads and the applier and the verifier it starts, and keeps, with
each path and each written byte, the calls that make, write, cut, link, rename or remove a file or
a directory, or sync one. The recorder answers `copy_file_range` with `ENOSYS`, so GNU `cat` 9 copies
by writes whose bytes the record holds. The case keeps the update's directory as it stood ahead of the worker,
ends the worker and the recorder behind the reply, and reads the directory again. It reads each
file, the record among them, up to 16 MiB (`MOST` in `tests/stack/power/states.rs`), about 11
times the record and 15,800 times the update's largest write, and fails by the file's name
where one holds more; the replay refuses a content above that bound. The record,
the logs and the judge's own runs stand beside the update's directory, outside it, in the case's
temporary directory, and reach no log or output: the case prints counts, and for a broken rule
the call behind its first broken state, by paths relative to the update's directory, with the
process id in a staging file's name replaced. Where `strace` is absent, cannot trace a child or
refuses the recorder's options (`--kill-on-exit` asks for strace 6.6 or later), `./check.sh`
fails at its step "the tracer" and the case alone fails, each with one line that names it. Where
it takes those options, traces a child and refuses the recorder's filter of calls alone, the
case fails by another line: that is a fault of the filter, on every host with that tracer.

Test code replays the record on the update's directory, in the record's order: a directory
made, a file made or cut, a write taken as an append, a link, a rename of a regular file between
paths it can place (`rename`, `renameat`, and `renameat2` with no flag or `RENAME_NOREPLACE`), a
removal, a file's sync and a directory's sync. A rename of a directory is not replayed: it is
refused as a file's op on a directory. It joins a call that another call's line splits, drops
failed calls and calls outside the directory, and passes an open that changes nothing and a copy
out of the directory.
A record it cannot account for ends the replay, with the record's line. It refuses:

- a line that is no call, signal or exit of a process id, a call whose arguments do not close,
  a resume of no call or of a call of another name, a call of one process ahead of its last
  one's end, and a call that never ended;
- a call in the directory whose return the record does not show, as of a process that ended
  inside it: it is no failed call, and it may have run;
- a sync or a rename that returned other than 0 or a failure, wherever it lies;
- a call it does not know that touches the directory or names a path relative to the working
  directory, that names an fd whose path the record shows in a form the replay cannot read, or
  that changes the file of an fd for which the record shows no path;
- a call it knows through an fd that the tracer marks `(deleted)`, a file whose name was
  removed, where that former name lies in the directory; outside it such a call is no op;
- a write into the directory whose bytes the record cut: a string with the tracer's mark of a
  cut, or fewer bytes than the call returned;
- two calls that overlap on one entry or on a directory and a name in it, and two that overlap
  on one file's content (a write, a cut, a sync or a link of it) under whatever names;
- a change or a write that began ahead of a sync's return and ended behind it, whatever the
  sync names: placed where it returned, it would stand behind a sync that it may stand ahead
  of;
- a call that the directory as replayed so far cannot take, which the kernel would have
  failed there: a directory or a link over a name that stands, a rename with
  `RENAME_NOREPLACE` over a name that stands, a name of the same file among them, or onto a
  directory, and a removal, a cut, a write or a sync of what does not stand;
- a record that, replayed whole, is not the directory as it stood behind the reply, byte for
  byte.

The recorder's filter and its string length are no promise of a whole record, so a record that
fails that comparison is refused ahead of any state.

**The model** is the least that `fsync(2)` promises. A file is one object with its content as last
synced and each it held since, whatever names it has. A change of an entry (a name comes to name an
object, or goes) is open from its call until a sync of its directory behind it; a rename is two
such changes, its new name's and its old name's: where one directory holds both names they are
one choice, applied or skipped together and closed by that directory's sync, as the kernel makes
them one change of it, and across two directories each is a choice of its own parent; a content
is open from a cut or a write until a sync of it; a sync of a content makes no name durable, and
an `fdatasync` of a directory, which promises no entry, is refused. The
directory as it stood ahead of the worker is durable. A crash point stands ahead of the first op
and behind each, and its states are:

- four ends: no open change or every one, each with every content as synced or whole;
- for each open choice, the least end with it and with the open changes that made the
  directories on its path, and the most end without it, and without the open change that made
  the old name too where the choice is a rename inside one directory;
- for each content a file held since its last sync, the least end with the file holding it, and
  the most end with it holding each content ahead of its whole one, its synced one among them.

A state is the tree reachable from the update's directory, so a name under a directory whose own
name is lost falls with it. Each distinct state is laid at the update's own directory in turn and
judged there by the runtime's own readers. Plain tests hold the model's rules on records written
by hand: a content's sync makes no name durable, a directory's sync makes its entries durable and
no content, a content stands at a crash point as last synced and as each content held since there,
a crash point's states are its ends and the states one choice away from them, a
name under an open directory falls with it, a staging file with its link and its removal leaves
one file under one name, a rename inside one directory is one change beside two creates, a
rename of a staged file onto a target that stood durable leaves, as whole trees ahead of the
directory's sync, the old target alone, the staged file beside it or the target with the new
bytes, the first not where the staged file stood durable too, so the replaced name is never
gone, and a split call is joined. Plain tests hold each of the four rules
on a record that breaks it, at the crash point worked by hand, and on one that holds it; the
one for `target` runs the shipped verifier on each laid state. One plain test holds the counts
and the line of a broken rule on a record whose counts are worked by hand.

**The four rules**, each judged at every crash point:

- `whole`: a result that stands is one that `UpdateResult::read` accepts.
- `evidence`: the evidence a result names stands and holds text by the process runner's rule.
  That rule is private to the runner, so the judge runs a copy of the evidence through the
  runner, as a command that writes the copy as its evidence.
- `target`: where a result reads `completed`, the shipped verifier, run by the process runner on
  the request's verifier instruction, passes on the state's target.
- `published`: the owner's or the successor's instruction, or the result, that the runtime
  published by a link stands with its bytes in every state from the crash point behind the first
  sync of its directory that follows the link, and at the record's end whether or not that sync
  was recorded.

The case prints the counts of crash points, states and distinct states, and of the states in
which a result stands, in which it reads `completed`, in which it names evidence, and that stand
behind a publication, and fails where one of the last four is 0, so a rule that no state reaches
cannot pass for one that holds. The case fails on the tree ahead of the ordered syncs, by
`evidence`, `target` and `published`, and passes on theirs.

**What is not established.**

- No power was cut. The model is the least that `fsync(2)` promises, taken on trust for the
  host's file system and disk, and a sync that returned 0 is taken as kept.
- A call is one step, so no write is torn and no file stands in part, which `fsync(2)` does not
  promise; `evidence` asks for text, not for the whole text.
- No rule reads an attempt's `instruction.md`. That it stands with its bytes ahead of a change of
  the target is held by the order of the calls alone, in the unit tests of
  `src/workflow/activities/order.rs`.
- No rule reads a former holder's notice, and the case moves no duty: `published` asks for an
  instruction's bytes to the record's end, which a notice in its place would break.
- At most one chosen change, with the changes that made the directories on its path, is turned
  away from an end, the two changes of a rename inside one directory counting as one; a state
  that needs two such choices is not built.
- A call stands where it returned. Two calls that overlap and are not refused (two changes of
  different entries, two syncs of different entries, or a sync that ends behind a change of
  another entry) are taken in the order of their returns.
- The directory ahead of the worker is read as files and directories by their paths: two names
  of one file that stood there would be taken as two files. The case lays none.
- A change that a kept call made is replayed with its own crash points or refused. What nothing
  sees is a change that a call the recorder did not keep made and a later call undid ahead of
  the reply: the round trip compares the directory behind the reply, so a call that was not
  kept shows only by its effect there.
- The engine's history is taken as durable, and a state is read as it lies: no state is handed
  back to a worker, and no rule speaks of what the engine was told.
- One scenario of the shipped example, on one host, shell, kernel and file system; a handoff, a
  failed verification and a result directory that the runtime creates are not recorded.
- The replay reads the call forms that some platforms alone have (`open`, `creat`, `mkdir`,
  `unlink`, `rmdir`, `link`), and no record holds them, recorded or written by hand: the
  tracer of the one platform the case ran on prints none of them.

## Replay across two builds

### The stage and the case

Ahead of the ignored tests, `./check.sh` builds a second build of the runtime beside the head:
the commit that `FACTORY_RUNTIME_REPLAY_BASE` names, else HEAD's merge base with
`refs/remotes/origin/main` where that is not HEAD, else `HEAD^1`, the commit the head stands
on; with a command given it builds the commit that the variable names, and none where it names
none; with the word `stack`, which runs no test, it builds none. A
lookup of that ref that fails for another reason than an absent ref ends the command with git's
line, where git 2.43 or later tells the two apart (`git show-ref --exists`). It
builds that commit in one
directory of its cache, `replay` under `FACTORY_RUNTIME_CACHE`,
under a lock that covers the lay, the build and the copy. The directory holds a target directory
that the stage sets itself, the stage's own copy of the program, `factory-runtime`, and `id`, the
record of the build that ended whole there: one line of the words `paths compared:`, the commit's
id, the machine (`uname -m`), the compiler's version line, the compiler's host and the word
`settings` with a SHA-256 of the caller's settings that the README lists, and a second line of
the SHA-256 of the copy. A compiler's version that is no one line as printed ends the stage. A
record written ahead of the
compare of the laid tree's paths begins with no such words, so that its build is made anew. Where
the record, a plain file compared byte for byte, is not the build's line with the digest of the
copy as it stands, or the copy is
missing, the stage removes the record first, then the copy, the worker's program
and the package's own artifacts; it lays the commit's tree by `git archive` in the command's
scratch directory, which the command's teardown removes, so that an archive or an extraction
that a killed command leaves behind writes nothing a later run reads, and builds
`cargo build --locked --bin factory-runtime` by the head's pinned toolchain, with the target and
the build directory both set to that directory, the build's target named as the compiler's
host, the `host` of `rustc -vV`, and the commit's id in `FACTORY_RUNTIME_COMMIT`, which a build
of the program names as its own. So the earlier build is one for the machine the command runs
on, and cargo lays it in the same place, whatever build target the caller's `CARGO_BUILD_TARGET`
or a configuration file names for the head's; under a named target cargo gives a caller's
`RUSTFLAGS` to the program's own units and to no build script. The kernel ends each of the
stage's four long
children (`cargo clean`, `git archive`, `tar`, `cargo build`), and the script of two builds behind
them, by SIGKILL when the command's
shell ends, by any signal, since `setpriv --pdeathsig KILL` starts it; a program that the script
started runs on to its own end. Behind the build the
command's shell copies the program from `debug/factory-runtime` under the host's directory of
the target directory to its own copy, under a
temporary name and a rename, runs that copy for its version, and writes the record last: the
command ends unless the copy ends at 0 and prints the commit behind a `+`. For a commit whose
source reads no `FACTORY_RUNTIME_COMMIT`, one ahead of `ae0d6b0`, the stage asks nothing and
says in one line that it cannot tell that program from another commit's. The target directory is a build cache
alone: what a compiler that cargo started, or a caller's build, lays at cargo's output path
behind the copy reaches no test. A `replay/tree` that an earlier revision of the stage laid is left as
it stands. Where the record is the build's, with the digest of the copy as it stands, and the
copy is a plain file with its execute bit, the build is
kept; a kept copy is started for nothing. Either way the stage copies its copy into the command's scratch directory and hands that
copy to the tests, or to the command given, in `FACTORY_RUNTIME_REPLAY_PROGRAM`, so no test holds a
path that a later stage
for another commit writes again. The stage prints the commit, a line of the rule that gave it, a line where the two builds' `src`,
`Cargo.toml` and `Cargo.lock` are equal, and the build's time or that the build is kept.
Its git calls run with replacement refs off (`GIT_NO_REPLACE_OBJECTS`), so no replacement ref
lays another tree under the named commit, and its archive reads no attributes file of the
caller's configuration or of the system's and converts no line end by a setting of the caller's
(`core.autocrlf`, `core.eol`); a clone's own attributes file (`info/attributes`) that holds a
byte or is no plain file ends the stage ahead of its git calls that read attributes, and a path
that a commit's own `.gitattributes` leaves out of the laid tree ends the command.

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

Two cases of `tests/stack/replay.rs` run on the pair, each with a schedule of its own. The first,
`replay::an_update_ends_under_the_other_build_with_its_history_replayed`, runs its schedule in
four runs side by side, each in a namespace and a
directory of its own: each build alone, and the two crossings, in which the first worker,
`request` and the first answer are one build's and the second worker and answer the other's:

1. A worker starts, and `request` starts an update of the shipped example.
2. Once the owner's instruction stands and the history shows that the workflow completed the
   task that took the end of the instruction's laying, the first build's `answer` sends one answer
   in a third name. The record keeps it out, so it changes no state, and it stands in the history:
   the command ends at status 1 by a build of `main` behind the tag `v0.2.1` that holds the change of
   issue 333, which stands in no release, and at 0 by each build that does not hold it, `v0.2.1`,
   `v0.2.0` and those ahead of them among them.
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

The second, `replay::an_update_behind_a_failed_install_ends_under_the_other_build`, carries an
update whose history holds two failed attempts, an install ahead of the stop and a read behind it,
in the same four runs. A script in front of the example's applier and of its verifier ends the
first run of each at status 1 with no evidence:

1. A worker starts, and `request` starts an update of the shipped example.
2. Once the owner's instruction stands and the history shows the task that took the end of its
   laying, the first build's `transfer` moves the duty to a third name. The install of version 2
   ends `failed` once and passes at its next attempt, and that name's instruction is laid.
3. Once the history holds that failed install and the laying's end and ends in a completed
   workflow task, the worker is killed by SIGKILL and the update's sticky task queue is reset.
4. A second worker starts, and its build's `answer` sends that name's answer. The first read behind
   the application ends `failed` with no finding, the second passes, and `request` ends inside the
   duty deadline of 20 seconds from its start.

Each run shows what a run of the first case does, with a `completed` result in the third name's
name, and its history holds two failed activities. On every pair but one that the pass-over below
passes over ("The engine's rule, and what a contributor keeps"), the four results are equal but
for id and directory, and the four lists are equal. So there a crossing replays the failed install
and what the first build did behind it, and the lists compare what each build does behind the
failed read, and the case rejects two builds that give other commands behind a failed end: behind
the install by a failed workflow task in a crossing, behind the read by the lists. The read fails
behind the stop since an update that has its answer takes no message until its result, so nothing
holds it still there for a stop.

A third case of that file, `replay::updates_end_under_two_builds_that_poll_beside_each_other`,
stops no worker: a worker of each build polls the one queue of one namespace at once, in one
directory, and four updates of the shipped example run side by side there, each under an id and a
result's name of its own and with a duty of 60 seconds:

1. Both workers start, and behind the line of each one's start, waited for no longer than 10 seconds
   since v0.1.0 writes none, the earlier build's `request` starts each update.
2. Once an update's owner's instruction stands and the history shows the task that took the end of
   its laying, answers in a third name follow, sent by the two builds' `answer` in turns and each
   read in a task of its own, until each of the two workers has completed a workflow task of that
   update, and at most 40 of them.
3. The head's `answer` sends the owner's answer, and `request` ends inside 60 seconds of its start.

The case fails at the first failed or timed-out workflow task, as the two cases above do, and where
40 such answers leave every task of an update with one worker, as a build that polls another queue
leaves it, v0.1.0 beside this tree. It shows each `request` at status 0, each update `completed` in
the owner's name, both workers alive behind the last result, and the target as it was laid down
with each request's line once behind it, and it prints the two workers and the workers of each
update's completed tasks in their order. So each update passes from the one build to the other
between two tasks, once or more, at places and in directions that the engine chooses: it hands
each task to whichever worker polls. The case compares no results and no lists, and it stops no
worker, so it shows no stop of the one build's worker beside the other's. For a row of
REPLAY-BREAKS.md its failed or timed-out workflow task on a pair counts as that of one of the two
cases above; its other failure shows that nothing crossed, and no break. With no earlier program
both workers are the head's.

### The list

`tests/stack/list.rs` reads a history as a list: each event's kind, an activity's type, a
signal's name, and a timer's deadline in whole seconds, which is the timer's start-to-fire time
plus the started time of the workflow task whose completion wrote it, less the time of the
history's first event. A timer whose sum is no whole number of seconds, to the nanosecond, fails
the reading with the timer named, but for the timer of a next install or a next read. That one
starts in the task that read the failed end before it, for one of the runtime's waits, 1 or 2
seconds (`WAITS` of `src/update/record.rs`), from that task's start, and the engine names a timer
by a number alone, so its start-to-fire time tells it: a timer of exactly 1 or 2 seconds reads as an
attempt's, by that wait, also where its deadline falls on a whole second. So a deadline's timer that
a task starts exactly 1 or 2 seconds ahead of its deadline reads as an attempt's too. A next
application's timer starts behind the read between, for what is left of its wait: where that is
neither 1 nor 2 seconds and its deadline is off the second, it fails the reading as any other timer
does; neither schedule reaches one. The list names no timer by its id or its order and compares no
start-to-fire time of a deadline's timer: two runs whose tasks start at other moments, and whose
start-to-fire times differ by as much, read one deadline's timer equal, and two such timers started
in the other order read apart.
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
keeps all three, and runs the two cases on the change's pair.

What fails the case, the first or the second by its own schedule:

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
  list holds the marker and the new commands, which the earlier build's lacks.
- A change of a command's attribute that changes a result, by the results, which the case
  compares as well as the lists.

A pull request that must break replay declares it: it adds its row to
[REPLAY-BREAKS.md](REPLAY-BREAKS.md) in the same change, with the word `refused` where one of the
two cases, run by `./check.sh` with no argument, fails on the pull request's pair by that change,
and `unseen` where both pass. A pair that a case refuses comes to the maintainers with the stage's
output, and the pull request's body shows beside it a run with `FACTORY_RUNTIME_REPLAY_BASE` naming
its own head, where every case passes.

What does not fail it: a change of a command's other attributes that alters neither a list nor
a result, and a change that the schedule does not reach. Its pass is then no word on that change:
neither schedule holds a cancel request (issue 185). The second holds two failed attempts, so it
reaches the wait between two attempts (issue 135), which landed ahead of it and which it passes
over. Each of the two is a row of the record.

The second case passes over one break, the one that "The wait between two attempts" states. Where
the earlier
build's own run of its schedule holds no timer of an attempt, and the head's own run holds both,
behind the failed install and behind the failed read, the earlier build stands ahead of the wait
between two attempts. The case then holds each build alone, prints one line that names the break
and that section, and passes over the two crossings and the comparison of the two builds. It reads
this from the two builds' own runs alone, each of which must have ended well and read as a list;
else the case fails. On every other pair the crossings must pass: on one whose earlier build holds
the wait, and on one whose head does not. Two plain tests of the case's module hold this on runs
written by hand: that the runs of a case are each build alone and the two crossings, and that the
second case passes over by the two builds' own runs alone, fails where a run did not end well, and
else compares the result and the list of every run.

### The walks of the two builds, and the kept line

The replay walk (`tests/replay_walk.rs`) gives, with no stack, every course of one update's tasks
inside the bounds that its head comment states: for each task the inputs, the commands and a digest
of the record's read-out. Plain `cargo test` holds the head's walk to the digest in
`tests/replay_walk/kept`, one line, which also names the kinds of difference from the build just
ahead that the change declares: `command`, `timer`, `handler`, `record`, `end`, each at most once and
in that order, or `none`; behind them stands `walk`, where lines of a walk were not compared.

Behind the earlier build and under its lock, the stage calls
`tests/replay_walk/two_builds.sh <earlier commit> HEAD`. The script lays both commits in the
command's scratch directory, builds each one's own walk in the earlier build's own target directory,
and replays each build's trace under the other: the earlier one's under the head is the upgrade,
and the head's under the earlier build the rollback, on every course inside the bounds. Each tree is
played by its own walk since the walk's file holds the model of the driver, and a change of the
driver's step changes the model in the same commit: one walk for both would read no build's driver.
It prints for each replay the count of each kind of difference, the shortest course to the first of
each and, ahead of the compare, the counts of the lines that it does not compare. Then it holds the
kept lines of the two commits to the kinds that both replays together found:

- Two equal lines with any difference are refused.
- Two lines that differ are refused unless the kinds found are exactly those that the head's line
  declares. The refusal names each kind found and not declared, with its shortest course, and each
  kind declared and not found. The counts are printed and not held.
- Where `FACTORY_RUNTIME_REPLAY_BASE` names another commit than the default's, or the earlier commit
  holds no kept line, two lines that differ are reported, and one line says that the declaration
  was not held against this base.
- A trace that is short of the count that its writer states, and a line that starts from a state
  that no line ahead of it reaches, are refused under any base. A line behind a difference of
  commands is neither: its kind of difference is what the rule holds.
- A line whose inputs the replaying walk does not take, one whose end the replaying build does not
  know, and each line behind one that is not compared are counted ahead of the compare. Where either
  replay leaves such lines, the kind found is `walk`, which the head's line declares like any other;
  so `none` says that every line was compared. A declared `walk` is refused where both replays state
  their counts and every line was compared.
- A replay states the counts of the two points above under five words. One that states none of the
  five, as the walk that stands on `main` since pull request 239 writes none, is named in the line
  of the kinds found: for it `walk` is neither asked nor refused, and no short trace and no line
  from an unreached state is told. One that states some of the five and not all is refused under any
  base, with the words that it lacks.
- A kind counts whichever gives it, a build's step or the form of its walk: a walk that writes a
  command in other words is found as `command`. The pull request's body says which kinds are the
  walk's own, and behind `walk` what its walk does not take or does not know of the other's trace.

A refusal ends the command above 0, and so does a failure of the script, with its cause on the
command's last line. Where the earlier commit holds no walk, the head's plays both, and a line says
so; where the head's then does not compile against that commit, the line reads
`the walk of two builds did not run: <the reason>` and the command goes on. A command given to
`./check.sh` runs that command, with the earlier build where the base's rule builds one, and the
walks of the two builds belong to the whole check, with no argument or with the word `cases`: a
command given calls none.

What a contributor keeps: a change of a command, of a timer's length or of a text that the record
keeps writes the new digest into `tests/replay_walk/kept` in the same commit and declares there the
kinds that the two builds differ by; a change of the walk alone writes the digest and declares the
kinds that the script finds, `none` where it finds none. The line is held against the default's
commit alone. A branch on a change that has not landed declares its kinds together with that
change's, and a clone fetches `main` ahead of the command. The file is never merged by hand: the
later of two changes takes the digest from its own run
on the merged tree and keeps its own kinds. A change that declares a kind adds its row to
[REPLAY-BREAKS.md](REPLAY-BREAKS.md), and so does a break outside the walk's reach, which leaves
the kept line as it stands. The declaration names a break and permits none. Neither
it nor the walks' report excuses a refusal by the stack's two cases above, and whether a declared
break is acceptable stays with the reviewer, the pull request's body and that record.

What the walks do not establish:

- What lies outside the walk's bounds, and what its model of the driver leaves open: the head comment
  of `tests/replay_walk.rs` and the entry "The kept line of the replay walk is how a pull request
  declares a break of replay" list both.
- An unmeant change of a kind that the line declares already: it passes with the meant one.
- A kind of difference that stands only behind another. A replay ends a course at its first
  difference of a command, of a timer's length or of an end, so what the builds do behind it is
  neither found nor declared.
- A course behind a line that is not compared. Where the two commits' walks take other inputs, most
  lines can stand behind such a one, so a report under `walk` is read with these counts.
- A pair whose earlier commit holds no walk where the head's does not compile, or whose base was
  named by hand.
- The driver's step itself: each walk's model of it is held to one recorded course, so a change of
  the step that leaves the model as it is passes.
- The tree of the earlier program. The script compares the paths and the bytes of the two trees that
  it lays itself with their commits, behind the plain tests and ahead of the stack's, and so finds a
  clone's own `info/attributes` that leaves a path out or rewrites a file; the stage then forgets
  the earlier program, which was laid under the same file. The stage's own lay sets aside what the
  script sets aside, the caller's and the system's attributes files, `core.autocrlf`, `core.eol` and
  `TAR_OPTIONS`, and compares its tree's paths with the commit's and no bytes, so what a commit's
  own `.gitattributes` rewrites in a file is found in the script's two trees alone.

### The wait between two attempts

The wait between two attempts of one kind on the target (issue 135, pull request 140) is a break of
replay in both directions. Behind an install or a read that ended `failed`, the build ahead of it
schedules the next attempt in the task that read the failed end, and the build with the wait starts
a timer there. So neither build carries, across that landing, a history of the other's that holds a
failed install or a failed read and the attempt behind it. Behind a failed application both builds
make the read first, at once. Where that read ends `failed` with no finding and a further read is
left, the two part at that next read, as behind any failed read. Where it states the change absent
and a further application is left, they part only where the read ends inside the application's wait.
No case carries an open update across either; on such a pair step 12 of the rehearsal fails by the
second, since the head does not replay a duty that the earlier build closed behind
such applications, and gives no read-out of it.

What an operator sees, as issue 196 reports: the other build's worker fails each workflow task of
such an update and prints nothing of it, and `request` gets no result, past the request's deadline
as well. What the one who changes the build does: let each such update end under the build that
started it, ahead of the other build's first poll, as [UPGRADING.md](UPGRADING.md) has it for every
open update. Where both have polled, keep a worker of the build whose worker read the failed end on
the queue until the update has ended: that is the build that started it, unless the update had
crossed before. The queue sends no task to one build by choice, and a task that reaches the other
build's worker fails all the same. As issue 196 reports, starting a worker of the history's
own build ended an update behind a failed install at once; it reports no such run behind a failed
read.

The same landing changed one more thing that a history of the other build meets, with every command
of every task equal: the reason that the record keeps for an answer refused while the present
version's installs have spent their attempts. The build ahead of the wait keeps `the duty moves to
version <v>, whose install has not returned`, and the build with it `the install of version <v>
failed; a transfer, the handoff or the request's deadline moves the duty on`. Installs that ended
`unknown` take no wait, so behind them the two builds give the same commands, and the engine's
library replays the history either way with no failed task. An update that one build carried past
a spent install and a refused answer therefore reads, under the other build, with the other reason
in its read-out and in an exported checkpoint. The second case does not show this difference: its
schedule reaches no spent install and no refused answer.

### What the case does not establish

- Two schedules, each crossed at one place, the wait for the answer.
- A first answer that changes no state, in the first schedule: the answer that counts is the
  carrying build's in both.
- A failed application, a second failed attempt of one kind, and a stop while an attempt's timer
  runs or a read is open. A crossing replays no failed read: the lists alone compare what the two
  builds do behind one.
- A further break on a pair that the second case passes over: its crossings are not judged there.
- A cancel request, and a timer other than the two deadlines' and those of a next install and a
  next read: neither schedule holds one, so a change of what a task gives behind either passes
  both cases. A cancel request is a row of the record (issue 185). Neither holds a laying open at
  its crossing, so a change of a laying's input passes both cases as well (issue 156), and so does
  the cancel of a laying that the record stopped naming while it was open (issue 260); each is a
  row of the record.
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
clone`. With a command given and no commit named the command says nothing of the stage it passes
over, and a two-build case given so runs the head alone. A host with no `git` fails the command at
its prerequisites, ahead of every build and of
the stage; the stage's own check for `git` is a second guard, whose line reads `git is not on the
PATH`, as a pass-over where the variable is unset and as a failure where it is set. The command
fails where the variable names no commit, or is set where the tree is the top level of no
repository; where the tree holds `.git` and git reads no repository there; where `flock` or
`setpriv` is
missing for a build; where the compiler names no host; and where the variable or the default
names a commit whose program `factory-runtime` cannot be built. Where the kernel's list of the
command's mounts names a mount point at
`replay` or below it, its target directory as well, the stage reads it ahead of a rebuild's first
removal, removes nothing and fails with the line that names the directory.
Where `replay` stands without the stage's mark,
the file `mark` that the stage writes in the directory it makes, the stage names it, removes
nothing and fails.
Where `replay`, `replay/target`, its `debug`, its directory of the host's name or that one's
`debug` is a symbolic link or no plain directory, or
`replay.lock`, `mark`, `id` or the script's lock `replay-walk.lock` in `replay/target` a link or no
plain file, the
stage names it, removes nothing and fails ahead of any open that could wait; so does a commit
whose tree tracks a symbolic link, by the link's name, and a merge base that git fails to compute
for another reason than no common commit, by git's own line.

## The cutover and the rollback rehearsed

### The case

The case, `rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once` in
`tests/stack/rehearsal.rs`, is a second user of the two builds that the stage above hands the
tests: it builds nothing, and it reads the earlier build's program through the replay module's
constant. With that program it runs one update forward, the earlier build first, and one back,
the head first, side by side, each with its own id, namespace and directory; with none it runs
one update on the head alone. One function runs each update over two programs, `first` and
`second`, with the example's request under its own id and deadlines of 20 seconds for the duty
and 30 for the request; the request's deadline bounds each wait. Each step's message names its
number:

1. `first`'s worker starts on the case's applier, and `first`'s `request` starts the update,
   with the owner `ada` and the successor `lin`.
2. Once the history shows the task that took the end of the owner's laying, `first`'s `answer` in
   the owner's name under version 1 ends at status 0.
3. The applier changes the target and, once step 2's `answer` has ended, kills the worker: the worker
   ends with no status 0, the
   request's line stands once in the target, and the history holds one application with no end.
4. The update's sticky task queue is reset, and `second`'s `transfer` to the successor,
   expecting version 1, is sent with no worker running.
5. Behind a made delay of 2 seconds `second`'s worker starts; the transfer ends at status 0, and
   its line names version 2 and the successor in the words of the build that sent it: the head's
   `version 2, moving to lin`, or, from the earlier build, that or `version 2, held by lin`.
6. `request` ends at status 0, with no failed or timed-out workflow task in the history, and the
   transfer's acceptance stands in the first workflow task that the second worker completed. The
   made delay of step 5 orders the two process starts alone: a failure at step 6 with the message
   that the transfer was not accepted in the second worker's first task, on a loaded host, is
   the delay's, and names no fault of the pair.
7. The target stores version 2.
8. `first`'s application instruction, which the applier kept, runs once more through the case's
   applier: status 3, an evidence that states version 1 and the stored 2, and the target and its
   stored version unchanged.
9. The line stands once, read ahead of step 8's late application, the result is `completed` in
   the owner's name, and the history holds one application, scheduled for one attempt of the
   engine's.
10. The closed record holds version 1 with the owner and version 2 with the successor,
    installed; one answer, under version 1, `counted`; and the application under 1 with the
    owner `unknown`, the install and the read under 2 with the successor `completed`, the read
    finding the change `present`.
11. The first workflow task behind the stop went to the workflow's own queue, and each workflow
    task was completed by the worker of its side of the stop, read from the process id by which
    the history names the worker that completed it.
12. Beside those runs one duty closes at a failed application under the earlier build, or under
    the head where no earlier build is given; that build's worker and `record`, and then the
    head's, read it out. The head's read-out holds every member of the earlier build's with an
    equal value at every depth: lists are of equal length and compared entry by entry, and an
    object may hold further members, so a build whose read-out gained a member passes. Where the
    two are one build, the read-outs are equal bytes. A build that does not replay the duty, drops
    or renames a member, changes a value, or lists an entry more or fewer fails here. The
    comparison has a plain check of its own on four made pairs
    (`a_read_out_holds_an_earlier_one_with_further_members_and_no_other_difference`).

A second case of the file,
`a_duty_closed_behind_a_failed_laying_or_resolution_reads_out_with_that_end_under_the_head`, reads
two duties out under both builds that closed at the assignment, behind a laying that met other bytes
at its instruction's name and behind an address with no holder. The head lists that end in
`instructions` as `failed` (issue 154), where a build ahead of it lists none, so step 12's
comparison would fail on such a duty by the lists' lengths; the case holds the head's one entry
and, by that comparison, every other member.

The case's applier hands the instruction, its change taken out, to the example's applier, which
compares the stated version with the stored one and stores an admitted one, and ends at that
applier's status where it is above 0. Behind status 0 an instruction that holds a change appends
the request's line with no look at the target, and behind its first append, which it marks by a
file, it keeps the instruction and kills the worker whose process id the case wrote. So a second
admitted application shows as a second line, and the kill falls behind the change of the target
and ahead of the acknowledgement.

Both builds of a pair that holds the worker that keeps no run (issue 122) hand no task to a
queue of a worker's own, so there the reset of step 4 changes nothing and step 11's queue holds
under any build; the reset serves an earlier build that keeps runs. That each task's worker is
the one of its side of the stop rests on the worker ids.

### What the case shows

Across the two builds, each way: the line once and one attempt of the application (P4); the
raised version stored at the target, and the former holder's late application refused there
with both versions in its evidence and the target's bytes unchanged (P5); the application whose
acknowledgement was lost read ahead of any application under the raised version and not applied
again (P6); one holder for each of the two versions, and each workflow task completed by the
worker of its side of the stop, with 0 failed and 0 timed-out tasks (P7). The pull request that
brought the case showed it failing against three planted defects, one changed line each: the
example's applier storing no admitted version, at step 7; its comparison with the stored version
never true, at step 8; and the record's step opening no read where one is due, at step 6 of the
run whose second worker is the head's, where the update waits for the successor's answer behind
the install and `request` ends at no status 0 inside the request's deadline.

### What the case does not establish

- One update each way, moved by one transfer at one place, the application of the owner's
  answer; a crossing at any other wait, and a move by the duty's deadline.
- A pair of two releases: the head's pair holds the duty contract in both builds, and a
  pair whose `src/` is equal shows the harness alone, as the stage's line says.
- A crash of the server or of the database, a second engine, and more than one host.
- Writers at the target that overlap: the case's append runs outside the example applier's
  lock, and the late application runs once, behind the update's end.
- An action under the version that the target stores already: the case runs none, so an
  applier that refuses the standing version as well passes it; the applier's plain tests
  (`tests/processes.rs`) hold that admission.
- Equal lists of the two runs' histories: the case compares none, so a pair whose commands
  differ in their order alone, which the engine refuses in no task, passes it; the replay's case
  above compares the lists.

## The two transitions

The duty contract names two high-risk transitions: the transfer of authority, and the boundary
between an effect and its acknowledgement. One model states both, written from the contract's
table "The two transitions for M5", its D1, D2, D4, D5, D6 and D7 and its property catalog, whose
sentences each statement quotes. It is test code, a module of the walk's test binary
(`tests/transitions/model.rs`, declared in `tests/transitions.rs`), and no second store; it
calls neither of the two functions, reads a record by its read-out alone and an event by its
kind and what it names: a transfer's name and the version it expects; a laying's name and
version and whether it stood; the entry number of an install, an application or a read whose
end it is, with how it ended (the runner's report or none, and whether an install or an
application returned), the evidence it brought and, on a read, the finding and the revision
its evidence states; and the moment of the task. It is a second statement beside the walk's
own rules, which each unit's
author wrote beside the functions.

### The map

| `state` of the read-out | The model's state | What the read-out shows with it |
|---|---|---|
| `held` | held under v by the holder | `authority_version` v, a `holder`, and v is 1 or its version states `installed_at` |
| `moving` | moving to v, to the holder | a `holder`, and v states no `installed_at` |
| `closing` | closing under v | no `holder`, and v's cause is `close` |
| `closed` | closed | the result is fixed; `result` stands once the reply wrote it |

The last entry of `versions` is v and names the read-out's `holder`. A read-out with another
state, `unassigned` among them, with fields that fit no row of its state, or with no acceptance
or no deadlines in its request, fails the check by the map.

### The five statements

1. *What may start.* Held under v: the holder's laying, an application and a read. Moving to v:
   the install of v alone. Closing under v: the install of v, then a read. Closed: the reply
   alone. Timers and the awaited answer start nothing. Each activity that the read-out's `open`
   names, and each action a step adds, is under the record's version and of a kind its state
   lets start, but the install of a version that the same step superseded. An instruction a step
   adds is the end of a laying that started while its version was held: the step's event is that
   laying's end, the instruction stands to the holder of its version at the step's moment, and
   the laying was named by `open` ahead of the step, as where the step itself fixes the result,
   or a step of its task stopped naming it by
   taking the next version or counting its holder's answer. To a duty that
   was closed ahead of the step, the listing is admitted in the task that fixed its result
   alone, by the moment of that fix, whatever else is stamped in its millisecond.
   Unit (b) of issue 154 adds two kinds of entry. A failed entry (`outcome` `failed`, with its
   `reason`) is the end of a laying that `open` named under a version its name held: its own end
   with no file laid, or the end of a laying that a step of its task stopped naming, by the
   deadline that bounds its tries or behind the engine's end of those tries. A resolution's entry,
   with no holder and no file, stands under version 1 by the resolution's end that found no holder,
   where no name holds the duty. No entry repeats a laying's end that stands. A laying's entry of
   `open` carries a `reason` only once the engine ended its tries, by the step's own end or as the
   record ahead of the step shows it, and the reason leaves with the laying.
   The read-out's `open` states a laying by its name and an install, an application or a read
   by its kind, with no version and no entry number. So the model takes a laying that `open`
   names as the holder's by that name, and an install, an application or a read as the open
   entry of that kind under the record's version; it cannot tell an activity opened under
   another version or for another entry where the read-out reads the same. The walk's own rules
   compare what the two functions keep open as typed values, each with its version and its
   entry number, with what the rules give (`hold` in `tests/transitions.rs`).
2. *The guards.* Each version a step adds rises by one, at the step's moment: by a transfer that
   expected the standing version, to the name it names; by the handoff, once, at the first task
   at or behind the duty's deadline (the read-out ahead of it names the duty's timer), where no
   answer counted under the standing version and its holder is another than the successor, to
   the successor; or by a close, once, the last version with no holder, at a task at or behind
   the request's deadline, at a cancel request, which is taken as that deadline, or at an end that
   can leave the duty unsettled (a laying's failure, an
   install's or an application's end other than a return, a read's end), over an action open or
   of unknown end with no read behind it that found the change present. A returned install's
   mark stays, and only the return of the standing version's install makes `moving` `held`.
   `closing` is left for `closed` alone, and `closed` is never left.
3. *An entry's end is written once.* An action keeps its number, kind and version; `open`
   becomes `completed`, `failed`, `refused` or `unknown` and stays, with the evidence it brought
   and, on a read, its finding and revision. An entry of unknown end holds no evidence and no
   revision, and a read of unknown end no finding, whichever step left it so. An end other than
   `unknown` comes by the event of
   that entry's end, as that event reports it, with the evidence that end brought; a read's
   finding is the one its end states (D5), and its revision the one its end's evidence states
   (D1, D7), none where it states none; an entry becomes `unknown` by its own end, by a version the step takes or by the fix,
   and where its own end reports otherwise only behind a move the step takes (a transfer or the
   handoff, which a task reads ahead of its ends, D2), or in a task at or behind the request's
   deadline in which a duty that was not closing takes its close or has its result fixed: a
   close that an end causes ahead of that deadline stands behind that end as reported, and a
   close's own install or read that its end reports is recorded as reported; an
   install's return stands on
   its version. Behind a refused application no action starts under its version.
4. *The close's order* (E2). The step that takes the close's version leaves the duty closing. The
   close's version holds its install first, and a read only behind that install's return. A
   closing duty is closed at its read's end, or at its install's end other than a return. Once
   the reply wrote the result, it reads `unread` with no evidence where the install did not
   return, the read passed its bound or stated nothing, else what the read stated, with that
   read's evidence (D6). A result fixed with no close leaves no application that may still
   write: one open, or of unknown end, with no read behind it that found the change present, or
   absent behind a returned install of a later version. A read that stands open writes nothing,
   so a result fixed at the timer over an open read with no close is admitted.
5. *The record's half of T2.* While v is the record's version and its install has not returned,
   a step adds no instruction under v and no action but that install; a further transfer
   supersedes v, and the install of v+1 may start. The first version takes no install, so this
   holds from a move or a close on, and not from the acceptance.

E1 holds with the install between: behind an application of unknown end that a transfer left,
the next action on the target is the new version's install, and the read stands behind its
return. Statement 5 admits no action but that install while the version waits, and the walk's
own rules hold, at every delivery, the one action open on the target to the entry the rules
open (`hold`). The walk's rule `read_before_retry` holds the other half of E1: behind an
application of failed or unknown end, a further application comes only behind a read that
found the change absent.

### The check

At every delivery of the walk's five runs, ahead of the walk's own rules, and at each task of
the course that brings a run to its first record (the owner's laying and counted answer of the
walk of the attempts, with the transfer over that answer's open application of the walk of the
installs, and with that transfer, the install's return, the read and the successor's counted
answer under version 2 of the walk of the attempts under a later version, and the task at the
request's deadline of the walk behind a fixed result), the model judges the
read-out ahead of the step and the one behind it, with the event and the moment of its task, and
with the moment at which the record ahead was fixed, which the read-out keeps no moment of: the
walk carries that moment in each node and in its node key, from a course's task as well, so the
model judges one record a node
with that moment beside it, and admits a laying's end to a closed duty in the task that fixed
the result alone. It
judges as well a step that an event the record does not wait for takes, ahead of the walk's
rule that refuses it. A statement that does not hold fails the walk with its name and the
deliveries that led there. The model counts the four states and five kinds of step: a move by an
explicit transfer, one by the deadline's handoff, the install's return, a close, and a fixed
result. Behind the walk of every order of events a count of 0 fails by name, so a walk with no
explicit transfer fails though its handoff reaches `moving`. Plain tests hold the model's own
steps on read-outs written by hand: an allowed step of each kind, and, for each refusal the
model states and each condition of it that no other statement holds first, a step that the
model refuses by that statement's name
and that reason, a read-out that fits no state among them, and a count of 0. A step that
passes, or that another check refuses, fails the test with its label.

The counts do not show a version superseded while it moves, the order of two events of one
task, or which schedule was held. Beside each, what one read-out shows: every version carries
its cause and whether its install returned, so statements 2 and 5 judge each version a step adds
and each install it starts; the entries of one list keep their order where their moments tie,
and statements 3 and 4 read the order of the actions, which is the order they started in; of a
schedule the read-out shows nothing, and each schedule on the stack shows its own by its order
record.

### The traces on the stack

Each cited property's trace runs against the implementation in a stack case, under
`./check.sh`:

| Property | Issue, group | The case |
|---|---|---|
| A1, one transfer a version | 28, group 2 | `of_two_transfers_that_expect_one_version_exactly_one_is_taken` (`tests/stack/transfer.rs`) |
| T1 and E1 | 30, groups 3 and 4 | `a_delayed_reply_is_read_before_a_retry_and_completes_once` and `a_crash_behind_the_effect_is_read_before_a_retry_and_completes_once` (`tests/stack/effect.rs`) |
| T2 | 29, groups 4 and 5 | `a_former_holders_late_action_is_refused_at_the_target` (`tests/stack/refusal.rs`), and the step of expired authority that group 5 added to `the_successor_completes_inside_the_deadline_where_the_lead_stopped` (`tests/stack_update.rs`) |
| E2 | 30, group 5 | `the_deadline_over_a_late_applier_closes_and_states_the_effect_absent` (`tests/stack/effect.rs`) |

### The two schedules

Two orders that no unit's case holds run on the stack (`tests/stack/schedules.rs`), each a named
order of events with its expected end, held by gates and no made delay. A schedule waits by the
engine, by a gate file, for a process's end, or for its worker's stop as the operating system
reports it, inside its request's deadline from its start: the case writes the moment that
deadline passes for its made applier, whose shell's waits end at it, and awaits each answer of
the engine it asks for, the history and the sticky queue's reset among them, inside it.

1. *A former holder's write between a transfer and the install's store*
   (`a_former_holders_write_between_a_transfer_and_the_installs_store_counts_once`). The owner
   answers, and its application waits ahead of its write; `transfer` moves the duty; the install
   of version 2 says in the order record that it runs and waits ahead of its compare and store at
   the target, outside the target's lock; the application writes and says so; the install stores
   and returns. Expected, by the read ahead of a retry: the write admitted under version 1; no
   instruction to the successor ahead of the install's return; one read that finds the change;
   no application under version 2; `completed` with the line once; the first application's
   entry `unknown`, its effect read as applied; version 2 stored. The history shows an install
   of version 2, by the version its input names, scheduled behind the transfer's accepted
   update, by the update's id, and returning, by its first attempt or a later one, ahead of
   every laying under version 2 and of every read of the history, which holds a read.
2. *The worker killed between an effect's end and its acknowledgement, with no applier or
   verifier running*
   (`the_worker_killed_between_an_effects_end_and_its_acknowledgement_reads_once`). A made
   applier appends with no look, writes its evidence, stops its worker (SIGSTOP), waits until
   each of the worker's threads reads stopped, and ends. The case reads from the operating
   system, by the id the applier recorded, that its process has ended (a zombie counts), kills
   the worker, reads by its own wait that it is gone, resets the sticky task queue and starts a
   second worker. Expected: one application of unknown end, a read that found the change, no
   second application, `completed`, the line once. It holds with 0 lines under `src/`, and the
   case reads both ends.

Each case keeps its own order record, the file `order` of its directory: the case writes each
gate it opens, each step it takes and each end it reads, the made applier each step it takes,
one line each, in the order they happen. The case proves its order by that record, and beside
it by its history's list ("The list" above), which holds the engine's events and no write at the
target, no compare or store and no process's end: the events it names stand in the list in
their order, with others between them, and no count of rows is read. Either one that holds
another order fails the case as "order not held"; a gate not met fails it inside its bound.

Three plain tests in the same file hold what the cases lean on, with no stack: the rule on
schedule 1's history, on histories written by hand, each with the end it expects word for word
(`a_read_dispatched_ahead_of_the_installs_return_is_no_order_held`); the bound of an answer of
the engine, by an answer that never comes
(`an_answer_of_the_engine_that_does_not_come_fails_at_the_deadline`); and the bound of a made
applier's wait, by a wait whose condition never holds
(`a_made_appliers_wait_ends_at_the_moment_the_case_wrote`).

### Assumptions

- The task's time is the engine's, and no host clock enters a record: clock faults are outside.
  The model reads the deadlines to the millisecond that the read-out keeps: the read-out
  writes the acceptance to the millisecond, so where an acceptance stands off a whole
  millisecond, a task less than one millisecond ahead of a deadline reads as at it. The walk's
  acceptance stands on a whole millisecond, where the model's reading is exact, and the walk's
  own rules read each deadline from the events' moments, to the nanosecond.
- One task's events apply in the order of the duty contract's D2, the request's deadline, a
  handoff that is due, the task's answers, its transfers, and then the ends of what the record
  keeps open, as the walk's group 2 holds them. A cancel request stands behind the messages of its
  task, as the engine hands a task's jobs over, and ahead of the ends; where its task reads a
  handoff that is due and no message, it stands ahead of that handoff, as the request's deadline
  does. One that waits for the open install of a resume is read behind that install's end, ahead of
  what the end would bring.
- The target keeps T1 and T2 as the refusal's direct tests hold them, with no workflow in the
  path: groups 1 to 3 of `tests/processes.rs`.
- One duty of one request, and the trust that `docs/TRUST.md` states.

### Bounds

- The walk's own moments (the two due moments and the last nanosecond ahead of each), its
  transfers (one taken a walk, to three names, expecting version 1 or 2) and its attempts (three
  a stage under a version); one event a task, with the driver's step behind a message. The walk
  behind a fixed result starts from one course, a task at the request's deadline. A cancel request
  comes over each record whose stage runs, in the task that reached it and, where a handoff is
  ahead, in the handoff's; behind it the walk delivers each end and no message, in that task and
  at the request's deadline. Behind each message that reads the request's deadline and so ends the
  duty, a cancel request of the message's own task leaves what that task leaves with none.
- Over the records that a resume starts, the walk across a resume holds a cancel request to what the
  same task leaves at the request's deadline: in the first task, alone and behind one answer that names
  the checkpoint's version; over the open install, alone and with each end of it, at the first task's
  moment, the duty's deadline and the request's; in the wait behind one failed install; and over the
  read and behind each end of it. Left out there, and held by the plain cases of group 2 on a resumed
  duty: the wait's due moment, installs that are spent, and an answer that counts in the request's own
  task.
- A duty from its first holding; `unassigned` is outside.

### What is not established

- The target's side beyond schedule 1's one order.
- A crash of the server or the database, and two live workers on one duty.
- What no step of the walk or of a schedule reached. Two such places are known. Outside a
  close, neither walk delivers a reported end of a read that leaves the duty uncertain (a
  failure with no finding, or a pass with none behind an application that did not return). One
  course written by hand takes the two functions there
  (`a_reads_reported_failure_that_closes_the_duty_stands_as_reported` in
  `tests/transitions.rs`): three such reads behind an application of unknown end, each behind
  a failed one opened by its wait's timer (issue 135), whose step the model holds as any
  other, the third
  closing the duty ahead of the request's deadline, each stored as reported and each step held
  by the model; no other order of such ends is run. And
  a refusal of the model shows a wrong step only where a record takes one: the walk of the
  correct record passes each refusal by, so each stands on its hand-written step and, for the
  five the ticket names, on a broken function.
- A record whose read-out reads the same: the read-out's `open` names no version and no entry
  (statement 1), and it keeps a deadline to the millisecond ("Assumptions").
- A close over an application that a read found absent behind a later version's returned
  install. Since the later head of the read before a retry (issue 30), the record fixes the
  result with no close behind a refusal that follows an application of unknown end which a
  later version's install fenced and a read found absent. So no step of a walk takes a close
  over such an application, and no test tells the ruled reading of a passed read, one that
  found the change present, from one in which such a read settles the application for the
  close's guard as well. A model changed in that one place passes its own steps and all three
  walks.
- By the counts: a version superseded while it moves, the order of two events of one task, and
  which schedule was held ("The check" above says what one read-out shows of each).

Four readings of the statements stand in `docs/decisions/47-two-transitions.md`, the entry this
pull request proposes for `docs/DECISIONS.md`, each where the ticket's words and
the correct record's steps part.
