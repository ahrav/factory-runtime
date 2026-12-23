# Upgrading and rolling back

This document says how an installation moves its workers and its clients from one pinned release
to another and back, and what must finish ahead of each move. It grants no use of the runtime:
[docs/ADOPTION.md](ADOPTION.md) says which evidence each use rests on, and a factory's own check
decides each one.

## Two builds serve one queue

Every worker of a namespace polls the one task queue of the workflow, and the worker names its
build to the engine by the package's version, with the commit behind a `+` where the build was
given one, and with no worker versioning, so the engine hands a
task to whichever worker polls first, of either build. A worker of a build that holds the
allocation polls a second task queue for it alone; a worker of a build that holds none, as
v0.1.0's, takes no task of an allocation on that queue and serves its duties on. A worker of one build can
then take a task
of an update that a worker of the other build started, and it replays that update's history
written by the other build. An update crosses between two builds only where each build replays
the other's histories, and the commands and the payloads that an open update has met decide that.

So the rule of every move: **every open update ends under the build that started it, ahead of
the other build's first poll**, in the move and again in its rollback. A worker of the next
build starts only once no update that a worker of the present build started stands open, and a
rollback starts a worker of the earlier build only once every update that the next build's
workers started has ended.

An update that v0.1.0 moved by a transfer, at its assignment as over an open application or an
open verification, and that then crossed against the rule, does not replay on a later build: a
later build reads the token of the call in a transfer's input, which v0.1.0's `transfer` does not
send. An update that a later build moved by a transfer over an open application or an open
verification does not replay on v0.1.0, which lays the new holder's instruction behind that
transfer's install where the later build reads the target first; one that a later build moved at
its assignment does, and one that it moved over such an open stage and whose install had not
ended at the crossing can still cross. Where the update does not replay, each workflow
task of it fails on the worker that took it, which prints nothing of it, and the update
stays open with no result, also past its request's deadline. The signs: `answer` ends at status
0, since the server takes the answer; a later build's `request` of the update's file ends at
status 3 and says that the update is open and that its result will stand, and v0.1.0's ends at
status 1 and says neither; `record` ends at status 1 with the engine's line, or ends with the
line that no worker gave the record in 15 seconds, a later build's at status 3 and v0.1.0's at
status 1; `transfer` ends at status 3 with no outcome. The
way back: stop each worker of the build that cannot replay the update, and start a worker of the
build that moved it, which is the one that started it unless it had crossed before. That worker
takes the update at the engine's next try of the failed task and carries it on by that task's
time. A deadline that passed meanwhile is read first: the duty's hands an open assignment
to the successor, and the request's fails the update at its open stage, which a later build names
`application` for an assignment behind one. An answer sent meanwhile counts from that task, where
the duty still waits for it.

Two further updates of an earlier build do not replay on this one. One whose address v0.1.0
resolved from a holders file to a name of over 200 bytes: this build holds the resolved pair to
the holders' rules and fails the assignment, where the earlier build laid the owner's instruction
or, at or behind the duty's deadline, installed the successor's version. And one whose application
the earlier build started on an answer that gives its name or its version twice, which `answer`
never sends: this build refuses that answer. The signs and the way back are those above, by a
worker of the build that read the resolution or counted the answer; the holder of a name of over
200 bytes answers by the `answer` of v0.1.0 as well, since this build's refuses that name. Where
this build is the first
to read such a resolution's return, no task fails: the update fails at `assignment` with its
result, and no worker brings it back.

An install whose attempts are spent leaves its duty `moving`; under the rule the update fails at
its request's deadline under the build that started it, unless the duty moves on first. Against
the rule, a later build counts the three failed runs of v0.1.0's install as one attempt spent: at
the update's next task, also where that task reads the request's deadline, it runs the install
again, up to twice, and where one passes ahead of that deadline it lays the holder's instruction.
This holds for a duty moved at its assignment, and over an open application, where it reads the
target too; one moved over an open verification does not replay. A duty that a later build left
`moving` behind its three failed installs does not replay on v0.1.0.

A reply that v0.1.0 scheduled for a failed application or a failed verification, and that is
left open across the move, gets no result file from a later build's worker. One for a failed
verification with evidence names it as a bare path, which the reply's decoder in a later build
refuses at each attempt. One for a failed application, or for a failed verification with no
evidence, decodes, and the result's writer refuses it at once for want of `effect`.

An update whose `result` or `target` an earlier build took under one of the runtime's own names
beside the result (`assignments`, `runs`, `holds`) in another ASCII letter case, or whose `result`
stands in a directory so named as `holds`, replays on a later build that tells those names in any
ASCII letter case, but each activity that this later build runs for it, save the resolution of an
address, is refused, its reply among them, so the update ends with no result, and what an
application changed and any hold it took stay, as the code reads, and no case runs that across two
builds.

A worker of a build ahead of the heartbeat of a laying and a reply, v0.1.0 among them, sends none
over either, so where it takes one that a build with that heartbeat scheduled, the engine ends each
attempt that takes longer than the heartbeat timeout of 3 seconds and tries it again, inside the
deadline that bounds it, until an attempt ends sooner or a worker of the later build takes it.

An update that a later build started or moved holds its result's path by a file under `holds/`
beside the result; where a worker of v0.1.0 ends that update, the file stays, and the later
build's `request` on that path starts nothing until the file is removed, as its line says. A
worker of an earlier build takes no lock of `holds`, so the fence that keeps a late removal off a
later request's hold stands for a directory once every worker that uses it runs this build. An
instruction that one of the two builds laid is another entry to the other, so a duty moved back to
a name that held it under the other build fails at `assignment`.

A worker reads a duty out in the form of its own build, so while workers of v0.1.0 and of a later
build serve one namespace, `record --out` gives one of two texts for one completed duty, by which
worker answers, and `export` refuses that duty as a record that changed between its two reads
where each build answers one of them; a duty held ahead of its answer reads in two texts as
well, since a later build writes the `outcome` of each entry of `instructions` and the `reason`
of an action that ended `unknown`, and v0.1.0 writes neither.

A worker reads a closed duty out by a replay of its history, so the rule leaves the closed duties
of v0.1.0 readable only in part: a later build's worker reads out and exports those that
completed or failed at the assignment, one that the duty's deadline handed to the successor at its
assignment among them, and none of these: one that v0.1.0 moved by a transfer, at whichever stage,
completed or failed; one moved whose install failed at each of its attempts; one closed at a failed
application or verification; one whose address v0.1.0 resolved from a holders file to a name of
over 200 bytes; one whose application an earlier build started on an answer that gives its name or
its version twice; and one whose request the later build's reader refuses, as it
refuses a result's path of more than one line. For these `record` and `export` end
at status 1 with the engine's line on a history that does not replay. A worker of v0.1.0 reads
those out, so the factory takes its read-outs under the build that ran the duties, ahead of the
move.

Of a closed duty that an earlier build ran, a worker of this build reads out more than that build
did: each entry of `instructions` states its `outcome`, and a duty that closed behind a failed
laying, or behind a resolution that found no holder, holds one entry more in that list, `failed`
with the reason that the duty's history gives, where a build ahead of this rule lists none (part
11 of [the contract's document](contract/v0.md)). So the two builds' lists differ in length there,
and a reader that compares them entry by entry finds them unequal. A case of the stack reads two
such duties out under both builds, an instruction's name that held other bytes and an address with
no holder
(`a_duty_closed_behind_a_failed_laying_or_resolution_reads_out_with_that_end_under_the_head`). A
duty whose laying failed to the duty's deadline and that the successor then held gains the
owner's entry the same way as the code reads, and no case runs that across two builds. An answer
in a name of more than 200 bytes, which an earlier build's read-out gives with its name and the
version it named, reads out under this build with neither, refused for that length or, where it
was read behind the duty's close, as the duty is closed. No case runs that across two builds.

## What the replay's stage shows for a pair

`./check.sh` builds a second build beside the head and carries updates across the two
([docs/VERIFICATION.md](VERIFICATION.md), "Replay across two builds" and "The cutover and the
rollback rehearsed"). Run at the tree of the later release with the earlier release named as its
base,

    FACTORY_RUNTIME_REPLAY_BASE=v<earlier version> ./check.sh

it crosses one schedule at one wait for that pair, and the rehearsal moves one update by a
transfer at one more place. Read the run by the step that ended it:

- A failure at a crossing shows that the pair does not cross there.
- A run that ends ahead of any crossing (a cache it refuses, a build that fails, a worker that
  never polls) compares nothing.
- Status 0 shows the crossings that passed and no other: other schedules, other waits and the
  updates of an installation are not shown.

Its pass alone lifts the rule above for no pair. The record of the kind rollback for v0.1.0,
[rollback.md](../release/evidence/v0.1.0/rollback.md), states two runs of `./check.sh` at a
commit of `main` behind the tag, whose tree holds the replay's case and not the rehearsal: with
v0.1.0 as the base the run ended at status 0, so no step ended it, and the replay's one crossing
passed each way; [docs/ADOPTION.md](ADOPTION.md) names each kind's record. For the move from
v0.1.0 to a later build the rule holds at either status: the two builds differ in what an update
reads ahead of a retry, which v0.1.0 does not hold ([docs/ADOPTION.md](ADOPTION.md), "Steps a
factory can remove"). At a tree that holds the rehearsal the stage with v0.1.0 as its base ends
above 0 at the rehearsal's step 12, since the head reads out no duty that v0.1.0
closed at a failed application, and at its run back, at its step 6, a crossing: the worker of v0.1.0
that takes the update behind the transfer reads the target ahead of no further application and
waits for the successor's answer, so `request` ends at no status 0 inside the request's deadline,
with no failed workflow task; the replay's case passes on that pair. A third kind on that pair
ends with a failed workflow task, and the stage as it stands does not run it: an update that one
of the two builds moved over an open application or an open verification and that the other then
took, as above. The stage's two-build case, which is the replay's, moves no update over an open
stage ahead of its crossing, and in the rehearsal the build that takes the update is the one that
moves it.

The applier is the target's side and moves with no build: v0.1.0 and every later build lay the
authority line that the example's applier reads, so no released build stands ahead of that
contract.

## The order of a move

From the present build to the next one:

1. The factory starts no further update on the present build: it holds back each `request` it
   would send, and each other client that starts updates on the workflow's queue in the
   namespace holds back its own, until step 5 has passed.
2. Each open update ends under the present build, by its answers or by its request's deadline.
   For each request the factory sent, wait for `request` to end with its result, which it reads
   once the update's workflow has closed. A record whose `state` reads `closed` shows no such
   end: the state reads so once the result is fixed, while the reply can still stand under
   `open`, and the workflow's last task follows the reply. The record shows the update's
   progress, as the README has it:

       factory-runtime record --request dashboard-update-1 --out record.json

   Where a `request` ended ahead of its result, the factory reads at its engine, by its own
   means, that the update's workflow has closed. A build later than v0.1.0 tries a reply with no
   count of tries and no deadline, so there an update whose result's path meets a system error
   stays open past its deadline until the error is cured or the update is ended from outside, and
   the move waits for it.

3. Ahead of this stop the factory takes each read-out of a closed duty that it needs under the
   present build, by `record`, or by `export` where that build has it, which v0.1.0 has not. Where
   the present build is v0.1.0, this holds for every duty that a transfer moved.
   Each worker of the present build is stopped by SIGTERM, with the wait the README states
   ahead of a kill, and ends at status 0 behind the scripts it runs, and the factory keeps each
   worker it stopped from starting again and starts no further worker of the present build
   until the move back. The factory then reads at its engine, by its own
   means, that the workflow's task queue in the namespace holds no open update and that no
   worker of the present build polls it: steps 1 and 2 cover the requests the factory sent, and
   an update that another client of the namespace started stands open beside them. The
   runtime has no command that lists either; where the factory cannot read both, the move
   waits. Where the read finds an update open, the move goes back to step 2: a worker of the
   present build starts once more, the one exception to the hold above, and carries the update
   to its end, and this step is taken anew. Behind the next build's first poll the same act
   holds: once each update that the next build started has ended, the next build's workers stop,
   a worker of the present build starts and carries the update to its end, and this step is
   taken anew.
4. The server holds the dynamic configuration key `frontend.enableCancelWorkerPollsOnShutdown`
   ahead of the next build's first worker, which reads it at its start and whose stop relies on
   it (README, "The worker and its stop"). A server that was started with no dynamic
   configuration file, as the stack of v0.1.0 starts it, is started again with one.
5. The workers of the next build start, as the README starts one:

       factory-runtime worker --apply "sh apply.sh" --verify "sh verify.sh"

   The factory's own `request`, `answer`, `transfer`, `record` and `export` move to the next
   build with them, and so do each other client that step 1 held back and each reader of the
   factory's result files: those files carry `version` 0, which
   promises nothing from one release to the next (README, "Releases"), so a client of one build
   can refuse a result that a worker of the other writes. Between v0.1.0 and a later build a
   `completed` result and one that failed at `assignment` read alike; one that failed at
   `application` or `verification` does not. v0.1.0's reader refuses the later build's at its
   `evidence` or its `effect`, and its `request` ends at status 1 with a line that names that
   field and no outcome. A later build's reader refuses v0.1.0's, which states no `effect`, and
   its `request` ends at status 3 and says that the update ended with no result of its own. So
   the factory reads a failed result of the build it leaves by the `request` of that build that
   started the update, or as a file.

   A reader of a read-out or of a checkpoint moves with the workers as well. Between a build
   whose entries of `instructions` state an `outcome` and one whose entries state none, `record`
   of either writes the read-out that a worker of the other returns, byte for byte; `export` and
   `next` refuse the other's at status 1, with nothing written and a line that names the field
   `instructions` and in it, on the build that writes no `outcome`, ``unknown field `outcome` ``,
   and on the build that writes one, ``missing field `outcome` ``. A build that bounds an
   answer's name refuses at `answers`, by the same two commands, a text of a build that does not
   where it holds an answer in a longer name. v0.1.0 has neither of the two
   commands. So a duty is exported, and its checkpoint read, by the build whose worker reads it
   out.

6. Behind it read the first update that the next build carries: its result and its record,
   whose `versions` and `actions` say who held the duty and what ran at the target.

The rollback is the same order with the two builds' parts exchanged: no update that the next
build started stands open ahead of the earlier build's first poll, and behind it the first
update that the earlier build carries is read the same way. A worker that was killed, or that
ended by another cause, leaves its updates open until a worker of the namespace runs: a worker of
the build that started them starts again and carries them to their end ahead of the move. Each
script a worker starts is the leader of a process group of its own. A later build's worker kills
that group at the script's end and at its 60 seconds; v0.1.0's kills it at the 60 seconds alone,
so a process that a script left behind its end runs on; and behind a killed worker nothing ends a
script it started. So ahead of a move from v0.1.0, as behind a killed worker of any build, the
factory sees that no script and no process that a script left still runs.

## A factory's own acts

The runtime runs none of these: holding back the assignments of a target and its requests
across the move; ending each open update, by an answer, by its deadline or, where step 2 has it,
from outside; reading at its engine that no update stands open on the workflow's queue and that no
worker of the build it leaves polls it; seeing ahead of a move from v0.1.0, and behind a killed
worker of any build, that no script and no process that a script left still runs; stopping and
starting the workers on its hosts, and moving its clients and the readers
of its result files with them; reversing a handoff to its existing path; and the export of a
duty at a safe pause, whose checkpoint [docs/MIGRATION.md](MIGRATION.md) states.
