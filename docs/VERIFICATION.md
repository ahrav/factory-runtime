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
that the stage sets itself, and the id of the commit whose build ended whole
there. Where that id differs from the commit, or the program `debug/factory-runtime` of that
target directory is missing, the stage removes the id first, then the worker's program
and the package's own artifacts; it lays the commit's tree by `git archive` in the command's
scratch directory, which the command's teardown removes, so that an archive or an extraction
that a killed command leaves behind writes nothing a later run reads, and builds
`cargo build --locked --bin factory-runtime` by the head's pinned toolchain, with the target and
the build directory both set to that directory; cargo's own lock on the build directory orders
two builds there. The kernel ends each of the stage's four long children (`cargo clean`, `git
archive`, `tar`, `cargo build`) by SIGKILL when the command's shell ends, by any signal, since
`setpriv --pdeathsig KILL` starts it; a compiler that cargo started may end its unit under
`deps/`, and cargo alone lays the kept program. It writes the id last, once the program stands
at `debug/factory-runtime`. A `replay/tree` that an earlier revision of the stage laid is left as
it stands. Where the id is the commit's and the program stands, the build is
kept. Either way the stage copies the program into the command's scratch directory and hands the
copy to the tests in `FACTORY_RUNTIME_REPLAY_PROGRAM`, so no test holds a path that a later stage
for another commit writes again. The stage prints the commit, a line where the two builds' `src`,
`Cargo.toml` and `Cargo.lock` are equal, and the build's time or that the build is kept.

Plain `cargo test` holds the stage on stand-ins of `git` and `cargo`
(`tests/one_command.rs`): in a world that is a repository the tests get a copy, in the scratch
directory, of the program built from the tree of the first parent, the same program where the
build is kept, and the variable's commit's program behind another commit's build, from that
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
default gives `HEAD^1` only where the local `refs/remotes/origin/main` is the landing's first
parent or holds the landing, and `FACTORY_RUNTIME_REPLAY_BASE=HEAD^1` names the landing's exact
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
missing for a build; and where the variable or `HEAD^1` names a commit whose program
`factory-runtime` cannot be built, or is built outside `debug/` of the target directory, as under
a caller's build target. Where the kernel's list of the command's mounts names a mount point at
`replay` or below it, its target directory as well, the stage reads it ahead of a rebuild's first
removal, removes nothing and fails with the line that names the directory.
Where `replay` stands without the stage's mark,
the file `mark` that the stage writes in the directory it makes, the stage names it, removes
nothing and fails.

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
   the request's deadline or at an end that can leave the duty unsettled (a laying's failure, an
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
  keeps open, as the walk's group 2 holds them.
- The target keeps T1 and T2 as the refusal's direct tests hold them, with no workflow in the
  path: groups 1 to 3 of `tests/processes.rs`.
- One duty of one request, and the trust that `docs/TRUST.md` states.

### Bounds

- The walk's own moments (the two due moments and the last nanosecond ahead of each), its
  transfers (one taken a walk, to three names, expecting version 1 or 2) and its attempts (three
  a stage under a version); one event a task, with the driver's step behind a message. The walk
  behind a fixed result starts from one course, a task at the request's deadline.
- A duty from its first holding; `unassigned` is outside.

### What is not established

- The target's side beyond schedule 1's one order.
- A crash of the server or the database, and two live workers on one duty.
- What no step of the walk or of a schedule reached. Two such places are known. Outside a
  close, neither walk delivers a reported end of a read that leaves the duty uncertain (a
  failure with no finding, or a pass with none behind an application that did not return). One
  course written by hand takes the two functions there
  (`a_reads_reported_failure_that_closes_the_duty_stands_as_reported` in
  `tests/transitions.rs`): three such reads behind an application of unknown end, the third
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

