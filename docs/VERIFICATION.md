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
a directory, or sync one. The case keeps the update's directory as it stood ahead of the worker,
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
on; with the word `stack` or a command given, which run no ignored test, it builds none. It
builds that commit in one
directory of its cache, `replay` under `FACTORY_RUNTIME_CACHE`,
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
the build directory both set to that directory and the build's target named as the compiler's
host, the `host` of `rustc -vV`. So the earlier build is one for the machine the command runs
on, and cargo lays it in the same place, whatever build target the caller's `CARGO_BUILD_TARGET`
or a configuration file names for the head's; under a named target cargo gives a caller's
`RUSTFLAGS` to the program's own units and to no build script. The kernel ends each of the
stage's four long
children (`cargo clean`, `git archive`, `tar`, `cargo build`) by SIGKILL when the command's
shell ends, by any signal, since `setpriv --pdeathsig KILL` starts it. Behind the build the
command's shell copies the program from `debug/factory-runtime` under the host's directory of
the target directory to its own copy, under a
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
clone`. A host with no `git` fails the command at its prerequisites, ahead of every build and of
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
`replay.lock`, `mark` or `id` a link or no plain file, the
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
and 30 for the request, which bound each wait. Each step's message names its number:

1. `first`'s worker starts on the case's applier, and `first`'s `request` starts the update,
   with the owner `ada` and the successor `lin`.
2. `first`'s `answer` in the owner's name under version 1 ends at status 0.
3. The applier changes the target and kills the worker: the worker ends with no status 0, the
   request's line stands once in the target, and the history holds one application with no end.
4. The update's sticky task queue is reset, and `second`'s `transfer` to the successor,
   expecting version 1, is sent with no worker running.
5. Behind a made delay of 2 seconds `second`'s worker starts; the transfer ends at status 0 with
   version 2, held by the successor.
6. `request` ends at status 0, with no failed or timed-out workflow task in the history, and the
   transfer's acceptance stands in the first workflow task that the second worker completed.
7. The target stores version 2.
8. `first`'s application instruction, which the applier kept, runs once more through the case's
   applier: status 3, an evidence that states version 1 and the stored 2, and the target and its
   stored version unchanged.
9. The line stands once, the result is `completed` in the owner's name, and the history holds
   one application.
10. The closed record holds version 1 with the owner and version 2 with the successor,
    installed; one answer, `counted`; and the application under 1 `unknown`, the install and
    the read under 2 `completed`, the read finding the change `present`.
11. The first workflow task behind the stop went to the workflow's own queue, and each workflow
    task was completed by the worker of its side of the stop, read from the process id by which
    the history names the worker that completed it.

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
