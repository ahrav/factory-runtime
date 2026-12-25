# Upgrading and rolling back

This document says how an installation moves its workers and its clients from one pinned release
to another and back, and what must finish ahead of each move. It grants no use of the runtime:
[docs/ADOPTION.md](ADOPTION.md) says which evidence each use rests on, and a factory's own check
decides each one.

## Two builds in one namespace

A move sets the workers of two builds in one namespace, one behind the other, and the engine's
names decide which part of this section holds for the pair. A build behind the change of the
engine's names (`docs/decisions/general-update-name.md`), this tree among them, and a build ahead
of it, v0.1.0 among them, name two task queues for an update: "Two builds that name two queues"
is for that pair, and holds the rule of every move, the names, the allocation and the read-outs
of a closed duty. No task and no read of one build's update reaches a worker of the other there,
so no crossing under "Two builds that share one queue" comes about between v0.1.0 and this tree. Two
builds on one side of that change name one queue: v0.1.0 and each build of `main` ahead of the
change, or two builds behind it. The rule holds for such a pair as well, and "Two builds that
share one queue" says what a crossing against it meets.

### Two builds that name two queues

Across the change of the names a worker polls the queue of its own build's names alone, so an
update goes on only while a worker of a build of its own names runs; and across any other change
the runtime promises to replay an update's history only on the build that wrote it (README,
"Operating a worker", item 5).

So the rule of every move: **every open update ends under the build that started it, ahead of
the other build's first poll**, in the move and again in its rollback. A worker of the next
build starts only once no update that a worker of the present build started stands open, and a
rollback starts a worker of the earlier build only once every update that the next build's
workers started has ended. [REPLAY-BREAKS.md](REPLAY-BREAKS.md) lists, change by change, which
histories a crossing against this rule does not carry and what the one who upgrades does.

A build behind the change of the engine's names (`docs/decisions/general-update-name.md`) names an
update's workflow `TargetUpdate` and its task queue `factory-runtime-target-update`. v0.1.0 and
each build of `main` ahead of that change name them `DashboardUpdate` and
`factory-runtime-dashboard-update`. This is a declared break of replay between the two groups of
builds, in both directions, and the rule above is the whole way across it. A worker of either
group polls its own queue alone, so an update that is left open across the move waits, with no
failed task and past its deadlines, until a worker of its own group runs again and ends it. A
command that reads or changes an update through a worker (`record`, `export`, `transfer`) gets no
answer for an update of the other group, open or closed; an `answer` to an open one, which the engine
holds for a worker of that group, ends at status 3 behind its 15 seconds by a build of `main` behind
the tag `v0.2.1` that holds the change of issue 333, which stands in no release, and at status 0 by
each build that does not hold it, `v0.2.1`, `v0.2.0` and those ahead of them among them; and
`updates` lists the open updates of
its own group alone. So across this change the factory takes each read-out that it needs of any
closed duty, and reads that no update stands open, by the present build ahead of step 3's stop.
An allocation that an unreleased build of `main` started on the duties' queue is deleted ahead of
that stop as well, as the README's "The allocation" states, and a first change of the next build
starts it anew.

The rule speaks of updates alone. A namespace's allocation never ends by itself and stays open
across every move, on a task queue of its own. A build that holds the allocation and
polls the run's queue replays it, whichever build wrote it, until a turn has carried it. A build
with the turn turns such a run where the engine suggests a new history, and hands the record
on in a form under a `version` of its own, which a build reads at its own version and with its
own members alone; under any other build the run's tasks fail or reach no worker. The one break
declared for it is the rollback over a run that a turn carried: `allocate` and `allocation` give
no value until a build with the turn serves the run again, with nothing lost inside the server's
bounds, and the duties go on. The stage's case of the turn takes over a run that an earlier build
with no turn started, one way. `a_run_carried_back_waits_whole_and_is_served_again` holds the way
back for what the run took ahead of it, and shows it only under an earlier build that serves the
allocation's own queue and holds no turn. Such a build knows no tell either, so while it serves a
run that has not turned, `allocation` counts no duty, and a build with the tell counts each of them
again. One command runs it so:
`FACTORY_RUNTIME_REPLAY_BASE=2c316bbdd73d1a7ce9db05788886c29b60fdab47 ./check.sh`.

A build with no allocation, as v0.1.0, does not know its workflow. Its worker takes no task of an
allocation on the allocation's own queue. Where the run stands on the updates' queue of the earlier
name, one read of it that reaches such a worker, by `allocation` or by `allocate`, which reads
first, stops it for good: it serves nothing more, writes nothing and does not end at a stop, so it
needs a kill, which loses nothing where it runs no script. While such a worker polls, a client of a
later build may send both commands where the run stands on its own queue or none stands, and
neither where it stands on the updates' queue of the earlier name; it sends no request with `tell`.

A worker reads a closed duty out by a replay of its history, and it is handed the read where it
polls the queue of the duty's own names alone, so no worker of a build behind the change of the
engine's names reads out or exports any closed duty of v0.1.0. A later build of `main` ahead of that
change, none of them a release, reads them in part: its worker reads out and exports those that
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

Beside these, step 5 of "The order of a move" says what a client of one of the two builds reads of
a result that the other's worker wrote, and which commands reach a worker of the other build; and
the paragraph on the names above says what a command of one build gets for an update of the
other's names while no worker of those names runs. Where one runs, it answers a read in its own
build's form, as the paragraph below on a duty read out in two texts says.

### Two builds that share one queue

This part is for two builds that name one task queue for an update, and v0.1.0 and this tree are no
such pair. Each crossing that a paragraph below states between v0.1.0 and "a later build", "this
build", "this one" or a build that it names by a change comes about only with a build
of `main` ahead of the change of the engine's names, none of them a release, and with no build
where its cause came to `main` behind that change, as with the two updates of issue 182 below: a
build behind that
change takes no task of an update of v0.1.0, and v0.1.0 none of its updates, so none of these
crossings comes about between the two.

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

A later build may cut a long history of an update: the update then goes on in a new workflow
run under the same id, whose one input is a carried record, a JSON object that holds the member
`carried`. The build of issue 292, one of `main` behind the tag `v0.2.1`, cuts no history and knows
that member alone. A rollback over such a cut stalls the update: under that build each workflow
task of it fails, also past its deadlines, and nothing of it is lost, until a worker of the later
build serves the namespace again and carries it on. Meanwhile `record` and `export` each end at
status 3 with the one line that says so (part 6 of [the contract's document](contract/v0.md)),
`transfer` ends at status 3 with no outcome, and none of the three ends a worker of that build,
where the input is no reference to the library's external storage, which fails ahead of the
workflow's own code. Under a build ahead of it, `v0.2.0` and `v0.2.1` among them, the first
`record` or `export` of such an update whose workflow run holds a completed task ends the worker
that takes it, and with it that worker's service of every other update. No build cuts a history
yet, so no such workflow run stands unless another client starts one. The rule above keeps an open
update from crossing so, and no ended one: `record` and `export` replay an ended update's history
as well, so take the ones you need ahead of a rollback to such a build. A start that is not one
JSON payload is no carried record, whatever its first payload holds: under the build of issue 292
`record` and `export` of it end at status 1 with the worker's refusal of an input that does not
read or, where no record came, at status 3 with `record`'s line, never with a carried record's.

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
3, since no task judges the answer, by a build of `main` behind the tag `v0.2.1` that holds the change
of issue 333, which stands in no release, and at status 0, which there says that the server took it,
by each build that does not hold it, `v0.2.1`, `v0.2.0` and those ahead of them among them; a later
build's `request` of the update's file ends at
status 3 and says that the update is open and that its result will stand, and v0.1.0's ends at
status 1 and says neither; `record` gives no record: at status 1 with the engine's line on a
history that does not replay, or, once a task of the update has failed on that worker, with the
engine's line or the line that no worker gave the record in 15 seconds, at status 3 by a build
behind pull request 167 and at status 1 by one ahead of it, v0.1.0 among them;
`transfer` ends at status 3 with no outcome. The
way back: stop each worker of the build that cannot replay the update, and start a worker of the
build that moved it, which is the one that started it unless it had crossed before. That worker
takes the update at the engine's next try of the failed task and carries it on by that task's
time. A deadline that passed meanwhile is read first: the duty's hands an open assignment
to the successor, and the request's fails the update at its open stage, which a later build names
`application` for an assignment behind one. An answer sent meanwhile counts from that task, where
the duty still waits for it.

A run's replay rule is fixed at its first completed workflow task (issue 236). A build ahead of that
change, v0.1.0 among them, can replay two workflow tasks as one, at the later one's time, on one
pass over a history and apart on the next, so the record can rule on one answer at two times. This
build has the engine's library keep each task's own time, and the library records that in the
history as the run's first task completes. Each later worker that takes the update follows what
stands there. So an update that began under a build of the present names ahead of that change keeps
that build's rule for its life, also under a worker of this build, and can still stop for good, as
the README has it ("Operating a worker", item 8). An update that began under this build keeps its
tasks' own times on a replay under such an earlier build as well, which holds the same library and
reads the record though it writes none; that undoes none of the other differences that this section
names. Between v0.1.0 and this build no worker takes the other's update at all, as the paragraph on
the engine's names says, so neither sentence applies to that pair.
An update that has stopped stays stopped under either build. Neither direction lifts the rule
above: open updates end under the build that started them ahead of the other build's first
poll, in the move and in its rollback. The stack case
`limit_an_update_keeps_the_replay_rule_of_the_build_that_began_it` crosses one update each way
between the head and its base.

An update with a failed attempt does not replay across the merge
`2b6eb88bc61e66b428e26b524d20dc90c57dcf52` (pull request 140, issue 135), in neither direction:
one whose history holds an install, an application or a read that ended `failed`, with the next
attempt behind it. Where a build ahead of that merge starts the next attempt at once, a build
behind it starts a timer first. v0.1.0 stands ahead of it: v0.1.0 leaves the tries of one install
or read to the engine, so its own updates hold no such attempt, and one that a later build ran
does not cross to it. Each task of such an update fails on the other build's worker, which prints
nothing, and while that worker serves it a later build's `request` that waits for it ends at
status 3 behind its whole wait, `answer` ends, as above, at status 3 by a build of `main` behind the
tag `v0.2.1` that holds the change of issue 333 and at status 0 by each build that does not hold it,
`v0.2.1`, `v0.2.0` and those ahead of them among them, `record` gives no record, as above,
and `export` ends as `record`
does, but at status 1 by a build ahead of the change of issue 153's unit (c).
One course holds: the update ends, its workflow closed, under the build that started it, whose
workers stay on the queue alone until then; one of them beside the other build's assures nothing,
since a task goes to whichever polls first. Where the update crossed already, each worker of the
other build stops, by the way back above, and a worker of the build whose task read the failed end
carries it on, also where step 3 below names the present build. The two-build stage below crosses no
such update over that merge. The schedule of the replay's first case holds no failed attempt. That
of its second case holds a failed install and a failed read, each with the next attempt behind it.
Over a pair with this break whose two builds poll one queue, that case prints one line that names
the break and passes over its two crossings. No such pair stands at this tree: each build ahead of
that merge, v0.1.0 among them, stands ahead of the change of the engine's names as well, so the case
fails there first, as "What the replay's stage shows for a pair" has it for v0.1.0.

A closed duty of one kind that a build of `main` between the merge
`001f6c3f5c76d08f38bcf258dbd121326386b292` (pull request 178, issue 52) and this change ended does
not replay on this build: a duty whose request holds `tell`, that a resume took up, and that ended
with no result and no reply, since the target refused the install behind the resume or since the
request's deadline, or a cancel request, which a build that holds pull request 259 takes as that
deadline, came with none returned. This is a declared break of replay, one way. The
earlier build sends the closing tell and ends the workflow in one task, in which the engine drops
that tell; this build ends it in the next task, behind the tell's outcome. So at that task this
build's worker finds no command for the end that the history holds: `record` and `export` of such a
duty end at status 1 with the engine's line on a history that does not replay, at each repeat, and
its workflow stays closed as it was. A worker of the build that ended the duty reads it out, so the
factory takes that read-out ahead of the move. Such a duty that is open ahead of its closing tell
crosses either way, and ends as the build whose worker takes that task ends it; one that this
build ended reads out under the earlier build as well. No build ahead of that merge holds such an
end, v0.1.0 among them, since none resumes a duty. No case runs this across two builds, and no run
shows one left open between its closing tell under this build and its end.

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
This holds for a duty that the due handoff moved. It does not for one that a transfer moved, at its
assignment as over an open application, since a later build reads the `token` of the call in a
transfer's input, which v0.1.0's `transfer` does not send; one moved over an open verification does
not replay either. A duty that a later build left
`moving` behind its three failed installs does not replay on v0.1.0.

A reply that v0.1.0 scheduled for a failed application or a failed verification, and that is
left open across the move, gets no result file from a later build's worker. One for a failed
verification with evidence names it as a bare path, which the reply's decoder in a later build
refuses at each attempt. One for a failed application, or for a failed verification with no
evidence, decodes, and the result's writer refuses it at once for want of `effect`. The other way,
a reply that a later build scheduled for a failed application or a failed verification is refused
by v0.1.0's decoder, or by its result's writer where the effect is `unread`, at each attempt, so it
gets no result file from a worker of v0.1.0 and stands until a worker of the later build takes it;
a reply for a completed update is written by a worker of either build.

An update whose `result` or `target` an earlier build took under one of the runtime's own names
beside the result (`assignments`, `runs`, `holds`) in another ASCII letter case, or whose `result`
stands in a directory so named as `holds`, replays on a later build that tells those names in any
ASCII letter case, but each activity that this later build runs for it, save the resolution of an
address, is refused, its reply among them, so the update ends with no result, and what an
application changed and any hold it took stay, as the code reads, and no case runs that across two
builds.

An update whose `target` an earlier build took inside one of those three by a second spelling of
the result's directory replays on a later build that tells that directory by its identity, and what
the later build refuses of it is one of three cases, read in this order. Where the `target` names
the result's directory by another name of that same directory, through a second mount of it that
shows the same device or in another letter case on a directory that folds case, each activity that
the later build runs for it, save the resolution of an address, is refused, its reply among them,
whether the directory stands or not and whether the host tells its rule or not, but while it does
not stand another letter case is told only as `str::to_lowercase` joins the names: the update ends
failed with no result, and what the earlier build laid, its hold and what an application changed
stay; where a worker of the earlier build published the result and stopped ahead of the reply's
end, that result stays, and the hold may be gone. Else, where the `target` differs by letter case
alone from a path in one of the three and the host does not tell whether the directory folds case,
the later build refuses it only while the result's directory does not stand, which is at its first
laying, with nothing laid, and at the reply behind it, so the update ends failed with no result.
Where the host tells that the directory does not fold case, the later build refuses no `target` for
its letter case that the earlier build takes. A worker of the earlier build carries each of these on
to its reply, so such an update ends on the earlier build first. This is as the code reads, and no
case runs it across two builds.

An update that `v0.2.1`, `v0.2.0` or a build ahead of them took though its `target` leads into one of
those three once the directories missing on it are made replays on a build that judges a path by
that place, which is one of `main` behind the tag `v0.2.1` and in no release: a `target` through a
link to a directory that did not stand yet, one that is itself a link to a name that did not stand
yet, and one that names a link inside one of the three. So does one whose `target` or result's
directory has links that do not end. Each activity that the build behind the tag runs for it, save the
resolution of an address, is refused, its reply among them, so the update ends failed with no
result, and what the earlier build laid, its hold and what an application changed stay. Let such an
update end on the earlier build first. This is as the code reads, and no case runs it across two
builds.

A build of `main` behind the tag `v0.2.1`, in no release, that passes a failed lookup on, and does
not read it as a name that does not stand, treats an update that `v0.2.1`, `v0.2.0` or a build ahead
of them took in this way. Where the worker's user cannot search a directory on the `target`'s path, each
laying is tried again to its bound and each install, application and verification fails its attempt,
and the reply writes the failed result. Where it cannot search one on the path of the result's
directory, the reply is tried again with no bound and the update stays open until that right is
back. Give the worker's user that right ahead of the move. This is as the code reads, and no case
runs it across two builds.

A worker of a build ahead of the heartbeat of a laying and a reply, v0.1.0 among them, sends none
over either, so where it takes one that a build with that heartbeat scheduled, the engine ends each
attempt that takes longer than the heartbeat timeout of 3 seconds and tries it again, inside the
deadline that bounds it, until an attempt ends sooner or a worker of the later build takes it.

An update that a later build started or moved holds its result's path by a file under `holds/`
beside the result; where a worker of v0.1.0 ends that update, the file stays, and the later
build's `request` on that path starts nothing until the file is removed, as its line says. A
worker of an earlier build takes no lock of `holds`, so the fence that keeps a late removal off a
later request's hold stands for a directory once every worker that uses it runs this build. An
instruction that one of the two builds laid is another entry to the other, so a duty moved back to,
or resumed for, a name that held it under the other build fails at `assignment`, or at `application`
where an application had started or, on a duty that a resume took up, an answer had counted; and a
duty that moves on from a name whose instruction the other build laid leaves that
file as it is, with its command that answers and no notice, and the record refuses that answer.
Between a build with a former holder's notice
(part 4 of [the contract's document](contract/v0.md)) and a build of `main` ahead of it whose
instruction has the item `- result: `, both hold one way alone, for the earlier build's worker over
the later build's file: the later build takes the earlier one's instruction for its own.

Between those two builds the input of a laying differs, and that change stops no history from
replaying, in either direction, since a replay compares an activity by its id and its type and reads
no input; what the paragraphs above name still does not replay. What does
not cross is a laying that stands open there: one that a build ahead of the notice and behind the
change of the engine's names scheduled fails each attempt that a later build's worker takes, ahead
of the activity's
own code, so that worker prints no line of it. The engine tries it again until the deadline that
bounds it, and there the update goes on as behind any laying with no file: the duty's deadline hands
the duty to the successor, and the request's, or a cancel request taken as it, fails the update.
A laying that v0.1.0 or another
build ahead of that change scheduled stands on the other task queue, where no worker of a build
with the notice takes it: its update waits, with no failed task, until a worker of its own group
runs again, as this section says of the engine's names above. The other way an earlier build's
worker takes a later build's laying, passes over what it does not know, and lays its own words with
no notice; where the later build had laid its own words there already and the laying had not ended,
the earlier build's worker refuses that file and the update fails at its open stage. The two-build
stage below shows none of this, since no laying is open at its crossing; the row of issue 156 in
[REPLAY-BREAKS.md](REPLAY-BREAKS.md) states it.

A resume does not carry such a laying across: it stands at no safe pause, so `export` and `resume`
refuse its duty with the laying named, or with `left_out` named where the read-out left entries out
under its cap, or, where one of the two builds has the counts of refused answers and the other has
not, with `answers` or `refused` named, as the row of issue 233 there states, and every laying of a
resumed duty takes its input from the build that resumed it. A resumed duty whose own laying is open
at the crossing is as any other here.

Between a build that cancels a laying which its update left behind (part 4 of
[the contract's document](contract/v0.md), issue 260), the first of which is a build of `main` behind
the tag `v0.2.1` and in no release, and a build ahead of it, `v0.2.0` and `v0.2.1` among them, no
history replays, in either direction, in which the record stopped naming a laying that was still
open: a transfer, the handoff, an answer that counted, the request's deadline, a cancel request or a
read that ended the update came
over the owner's or a later holder's laying ahead of its end, as where that holder's directory
refused its file for some seconds. The later build's history holds the laying's cancel at that task
and lays for the next holder behind its end; the earlier build's holds no cancel and lays at the
install's return. Each task of such an update fails on the other build's worker, open or closed, so
the rule above holds for it: it ends under the build that started it, and its read-outs are taken
there. A history in which each laying ended ahead of what moved the update on, or in the task of it,
replays on both as far as this change goes, and so does one whose first task started a laying and
moved past it, where that laying ended ahead of the next task or in it. The row of issue 260 in
[REPLAY-BREAKS.md](REPLAY-BREAKS.md) states it.

v0.1.0 holds a request's paths to `assignments` and `runs` alone, and a later build to `holds` as
well: where an update that v0.1.0 took has `holds` as its result's name or its result's
directory, or its target in the `holds` beside its result, a later build's worker refuses each
activity that writes by those paths, the laying and the reply among them, and the update ends with
no result.

A worker reads a duty out in the form of its own build, and it is handed the read where it polls
the queue of the duty's own names alone. So while workers of v0.1.0 and of a later build of `main`
ahead of the change of the engine's names serve one namespace, `record --out` gives one of two
texts for one completed duty, by which worker answers, and `export` refuses that duty as a record
that changed between its two reads where each build answers one of them; a duty held ahead of its
answer reads in two texts as well, since a later build writes the `outcome` of each entry of
`instructions` and the `reason` of an action that ended `unknown`, and v0.1.0 writes neither. While
workers of v0.1.0 and of a build behind that change serve one namespace, a worker of the duty's own
build answers each read, so `record --out` of either build gives one text for one duty, in the form
of the build that ran it, and this build's `export` of a duty of v0.1.0 ends at status 1 at each
repeat, with nothing written and the line that names the field `instructions` and
``missing field `outcome` ``, as step 5 of "The order of a move" has it for a read-out.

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

`record --out` of a build of `main` that holds this rule, behind the tag `v0.2.1` and in no
release, refuses, at status 1, a name that finds a published result of more than one link by a
spelling that the directory joins to the result's and lowercasing does not, where that of `v0.2.1`,
of `v0.2.0` and of the builds ahead of them replaced that result, and `export`, which writes over no
entry under any of these builds, holds its `--to` to the same comparison; no history changes.

## What the replay's stage shows for a pair

`./check.sh` builds a second build beside the head and carries updates across the two
([docs/VERIFICATION.md](VERIFICATION.md), "Replay across two builds" and "The cutover and the
rollback rehearsed"). Two commands show a pair of releases, each by a case of its own, run at the
tree of the later release with the earlier release named as its base:

    FACTORY_RUNTIME_REPLAY_BASE=v<earlier version> ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output replay::an_update_ends_under_the_other_build_with_its_history_replayed
    FACTORY_RUNTIME_REPLAY_BASE=v<earlier version> ./check.sh cargo test --locked --test stack_update -- --ignored --exact --show-output rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once

The first crosses one schedule for that pair at one wait, that of the replay's first case, which
holds no failed attempt, and makes the record of the kind
rollback; the second moves one update by a transfer at one more place and makes the record of the
kind rollback rehearsal ([docs/RELEASING.md](RELEASING.md), "Each kind's command"). The whole of
`./check.sh` with the same base runs both among every ignored test, and beside them the replay's
second case, whose schedule holds a failed install and a failed read. A failed case there hides no
case of another test binary: each binary runs, each failed case is named, and the command ends
above status 0 with the outage's step not started. Read a run by the case and the step that ended
it:

- A failure at a crossing shows that the pair does not cross there.
- A run that ends ahead of any crossing (a cache it refuses, a build that fails, a worker that
  never polls) compares nothing.
- A run whose output holds no line `the earlier build of <commit>, beside HEAD` with the earlier
  release's commit ran the case on the head alone, at status 0 as well, and compares nothing: no
  base was named, or the tree's `check.sh` stands ahead of issue 262 and passes over the base for a
  command given.
- Status 0 shows the crossings that passed and no other: other schedules, other waits and the
  updates of an installation are not shown.

Its pass alone lifts the rule above for no pair. The record of the kind rollback for v0.1.0,
[rollback.md](../release/evidence/v0.1.0/rollback.md), states two runs of `./check.sh` at a
commit of `main` behind the tag and ahead of the change of the engine's names, whose tree holds the
replay's case and not the rehearsal: with
v0.1.0 as the base the run ended at status 0, so no step ended it, and the replay's one crossing
passed each way; [docs/ADOPTION.md](ADOPTION.md) names each kind's record. For the move from
v0.1.0 to a later build the rule holds at either status: the two builds differ in what an update
reads ahead of a retry, which v0.1.0 does not hold ([docs/ADOPTION.md](ADOPTION.md), "Steps a
factory can remove").

At a tree behind the change of the engine's names each of the two commands ends at status 101 with
v0.1.0 as its base, by that declared break, and carries no update across. The replay's case ends in
its run `earlier-alone`, which has v0.1.0 on both sides of the stop, at its first assertion on a
queue's name: the first task behind the stop went to v0.1.0's queue,
`factory-runtime-dashboard-update`, where the case looks for the head's. So neither crossing is
judged there. The rehearsal ends each way at its step 5, where the transfer of one build, sent for an
update of the other, has no outcome in 15 seconds; and at its step 12 the head's `record` of the duty
that v0.1.0 closed gets no answer in as long.

The whole of `./check.sh` over that pair ends at status 101 as well. A case of its stack that has
one of the two builds take up what the other started or closed fails by the same break of the names.
A case that needs an allocation of the earlier build ends at its bound, ahead of any crossing, since
v0.1.0 holds no allocation. Beside the replay's case and the rehearsal's, these failed where the
command was run, at c03865d02758a719405e4e2dd115df2e661ed267, and a later tree can hold others:

- `joined_tasks::limit_an_update_keeps_the_replay_rule_of_the_build_that_began_it`, which crosses a
  replay rule, by the names. It runs both ways at once and ends by whichever wait fails first, each
  ahead of its transfer. From the head to v0.1.0 that is its wait for the application behind the
  owner's answer, since the worker of v0.1.0 polls another queue and takes no task of the update.
  From v0.1.0 to the head it is its wait for the owner's instruction, since the head's `request`
  starts the update on a queue that the worker of v0.1.0 does not poll.
- `rehearsal::a_duty_closed_behind_a_failed_laying_or_resolution_reads_out_with_that_end_under_the_head`,
  the case of two duties that the earlier build closed at the assignment, by the names: at the head's
  `record` of the first of them, which gets no answer from a worker of the head.
- `replay::an_update_behind_a_failed_install_ends_under_the_other_build`, the replay's second case,
  by two causes. The three runs that hold v0.1.0 end with no result in time. The two that v0.1.0
  starts end ahead of the stop, where the case waits for one failed install in the history: v0.1.0
  gives an install to the engine with three attempts (`ACTIVITY_ATTEMPTS` of its
  `src/workflow/mod.rs`), so an install that fails once and then passes leaves no failed end there.
  That is no break of the names. The one that the head starts ends behind the stop, where v0.1.0's
  worker polls the other queue, by the names.
- `turn::a_run_carried_back_waits_whole_and_is_served_again`, the case of an allocation carried back,
  by the want of an allocation: at its bound in its control run, which a worker of the earlier build
  serves alone, ahead of any crossing. The worker of v0.1.0 polls no queue of an allocation and takes
  no task of that run. That is no break of the names, and it is read from the two builds' code and
  from where the case stopped.

The stage as it stands does not run one kind of crossing: an update that one
of the two builds moved over an open application or an open verification and that the other then
took, which between v0.1.0 and a later build of its names ends with a failed workflow task, as
above. The replay's cases, the stage's two-build cases, move no update over an open
stage ahead of its crossing, and in the rehearsal the build that takes the update is the one that
moves it.

The applier is the target's side and moves with no build: v0.1.0 and every later build lay the
authority line that the example's applier reads, so no released build stands ahead of that
contract.

## From v0.1.0 to v0.2.0 and back

`v0.2.0` stands behind every merge that this document and [REPLAY-BREAKS.md](REPLAY-BREAKS.md) name,
so "a later build" and "this build" read as `v0.2.0` here. No update crosses between the two
releases, in either direction. A worker of `v0.2.0` takes no update that `v0.1.0` started, and a
worker of `v0.1.0` none that `v0.2.0` started, since the two poll different queues. An update that
is left open across the move waits past its deadlines until a worker of its own release runs again.
So an operator takes the order below as it stands: each open update ends under the release that
started it, and each read-out that is needed of a closed duty is taken there, ahead of the stop.

The declared breaks of the pair, each with its direction, by the rows of REPLAY-BREAKS.md:

- **The engine's names (249), both ways.** It alone keeps every update from crossing, so the breaks
  below are met by no worker of this pair. They tell which other build of `main` would meet them.
- **A move over an open stage (30), both ways.** The two differ in what an update reads ahead of a
  retry.
- **A duty left `moving` behind three failed installs (30), both ways**, and **the reply of a failed
  application or verification (30), forward**, whose earlier form states no effect.
- **The wait between two attempts (135), back**, which is a timer in the history. `v0.1.0` leaves the
  tries of one install or read to the engine, so its own updates hold no such attempt.
- **The token of a transfer's call (153), forward.**
- **A cancel request in the history (185), both ways.**
- **A holder's name of over 200 bytes (71, and 182's resolved pair), forward**; **a line break in a
  result's path (77), forward**; **a result's name that begins like a staging name in another letter
  case (149), forward**; and **an answer that gives one field twice (182), forward.** The later
  release's reader refuses each.
- **The request's field `tell` (106), back.** The earlier release refuses the request.

The rows of 52, 156, 233, 289 and 182's unit (c), and 185's row on a resumed duty, speak of builds
of `main` between the two releases or of commands that `v0.1.0` has not.

What each kind's command gives for the pair, with `v0.1.0` as the base, stands under "What the
replay's stage shows for a pair": the replay's case ends at status 101 where the first task behind
the stop goes to the queue of the other names, and the rehearsal's case ends at status 101 where a
transfer between the two builds has no outcome. The two records of `v0.2.0` that state those ends
stand on `main`, `release/evidence/v0.2.0/rollback.md` and `release/evidence/v0.2.0/rehearsal.md`.
The rehearsal's three properties are at most one writer, a former holder's late action refused at
the target, and an uncertain effect read ahead of a retry. No run shows them on a pair with
`v0.1.0`. The clean checkout's run shows them on the release's commit and its first parent, which is
one source under two numbers.

The database moves as well: `v0.1.0` pins PostgreSQL 17 and `v0.2.0` pins 19
([VERSIONS.md](VERSIONS.md)).
The stack of `./check.sh stack` starts anew at each start and carries nothing over. An installation
that keeps its histories moves its cluster by PostgreSQL's own means, with the server stopped.

## From v0.2.0 to v0.2.1 and back

No change behind `v0.2.0` breaks a replay, so an open update crosses in both directions, and
[REPLAY-BREAKS.md](REPLAY-BREAKS.md) has no row between the two. The engine's names, the pins of the
server and of PostgreSQL and the files of `version` 0 are the same. The order below still holds
whole for a factory that keeps to the rule of every move. A factory that lets updates stay open
stops a worker of `v0.2.0` by SIGTERM, waits for its end and starts the worker of `v0.2.1`, and the
other way round in a rollback. The adapter's profile names the release and the binary's sum, so a
round of the adapter over an open update takes the profile of the release whose adapter it runs.

Behind `v0.2.1` these changes landed, which this document or REPLAY-BREAKS.md names and which
`v0.2.1` does not hold: a request's paths judged where a making would reach (issue 286); a result's
entry told under another spelling (issue 186); a laying left behind cancelled (issue 260); the
refusal of a carried input (issue 292); the worker's lines at its start, stop and end (issue 297);
`answer` ended by the record's verdict (issue 333); the refusal of a record whose resume's mark
stands ahead of a transfer's version (issue 355).

The two records of `v0.2.1` that hold this stand on `main`, `release/evidence/v0.2.1/rollback.md` and
`release/evidence/v0.2.1/rehearsal.md`, once its records are laid.

## The order of a move

"v0.1.0" is the release's tag, whose program has no `--version` and whose worker writes no line at
its start; "a later build" is any build of `main` behind that tag; and "this build" is the tree that
holds this document. No command prints these names: `--version` prints the package's version, with
the commit behind a `+` where the build was given one.

From the present build to the next one:

1. The factory starts no further update on the present build: it holds back each `request` it
   would send, and each other client that starts updates on the workflow's queue in the
   namespace holds back its own, until step 5 has passed. Ahead of step 3's stop, while the workers
   still run, the factory reads in the namespace's description at the server, by the call that the
   README gives for it ("Operating a worker", item 7), whether the server
   holds the key that step 4 names, so that it knows whether step 4 starts the server again. Callers
   of an earlier build's `allocate` stop here as well, also where no allocation stands: by a build
   that holds the allocation and gives it no queue of its own, a first change starts one on the
   duties' queue of the earlier name, which no worker of this build serves.
2. Each open update ends under the present build, by its answers or by its request's deadline.
   For each request the factory sent, wait for `request` to end with its result, which it can
   take ahead of the workflow's close. A record whose `state` reads `closed` shows no such
   close: the state reads so once the result is fixed, while the reply can still stand under
   `open`, and the workflow's last task follows the reply. The record shows the update's
   progress, as the README has it:

       factory-runtime record --request dashboard-update-1 --out record.json

   Behind each `request`, with or without its result, the factory reads at its engine, by its own
   means, that the update's workflow has closed. A build later than v0.1.0 tries a reply with no
   count of tries and no deadline, so there an update whose result's path meets a system error
   stays open past its deadline until the error is cured or the update is ended from outside, and
   the move waits for it. An update that has stopped, as the README has it ("Operating a worker",
   item 8), ends by no answer and no deadline: a termination ends it (item 6 there), with no
   result, and the move goes on once the engine lists it no more. So does the update that a duty
   left open here, once a resume has installed the duty's raised version on another installation
   ([docs/MIGRATION.md](MIGRATION.md), "The rule"): no worker of this installation carries it on,
   and a termination ends it. The engine's list does not tell such an update from another: the
   operator knows it from the migration.

   An operator who is not the caller, and so waits for no `request`, reads the open updates,
   where the present build has the command:

       factory-runtime updates

   It prints one line for each open update of the namespace and a last line with their count, from
   the engine alone, with no worker and without the allocation. v0.1.0 and the first builds behind
   it have no such command: there the read is the engine's own list of that build's open updates,
   the workflows that run, by the call that item 7 of the README's "Operating a worker" gives and
   by the names that "Two builds in one namespace" gives. One update that `updates` no longer lists is
   read by its id at the engine under any build (README, "Operating a worker", item 7).

   `updates` finds work and proves no drain. A run of it with no last line is no whole look, and a
   count of 0 says that the engine's list showed no open update of that build's type; the list can
   miss a start of the last moments. So ahead of step 3's stop the factory accounts for each start
   that any client sent, one with no answer among them, by its id at the engine, and keeps the
   workers of the present build while one is open or unaccounted for. Step 3 looks once more behind
   the stop.

3. Ahead of this stop the factory takes each read-out of a closed duty that it needs under the
   present build, by `record`; where that build is v0.1.0, every duty that a transfer moved is among
   them. `record` asks for one update by its id and writes the read-out that the worker returns; a
   history that replays can still give one above the cap, which the command refuses (README, "The
   record"). `export`, where that build has it, which v0.1.0 has not, asks by the same question and
   writes the same record with its files as a checkpoint, only at a safe pause, which the README's
   "The export of a checkpoint" states for a closed duty. So the factory holds each file it needs
   ahead of the stop.
   On the stack that v0.1.0's `./check.sh stack` serves this is the last moment for any: step 4
   replaces that stack, every history of its namespace goes with it, and neither a read-out nor
   the rollback brings one back, so a factory that needs the histories stops the move here.
   Each worker of the present build is stopped by SIGTERM, with the wait the README states
   ahead of a kill, and ends at status 0 behind the scripts it runs, and the factory keeps each
   worker it stopped from starting again and starts no further worker of the present build
   until the move back. The status is its launcher's to read. This build's worker writes one line at
   the signal; at a failed end, its own and not a script's, it writes
   `factory-runtime: the worker stopped: <cause>` and ends at status 1. At a clean end the worker of
   `v0.2.0` and of `v0.2.1` writes none; one that holds issue 297's change, which stands on `main`
   behind the tag `v0.2.1` and in no release, writes `factory-runtime: the worker has ended, at
   status 0: its polls are ended and each command it started has ended`, which says nothing of a
   script that its runner lost, whose attempt's own line names it. A line can be lost, so the
   status is the sign. A worker started in a session of its own,
   with nothing that waits for it, leaves its status with nobody: the factory sees that the
   process is gone, and reads how it ended in the line of its end, where one was written. The
   factory then reads in the engine's own view (README, "Operating a worker",
   item 7) that the workflow's task queue in the namespace holds no open update and that no
   worker of the present build polls it: steps 1 and 2 cover the requests the factory sent, and
   an update that another client of the namespace started stands open beside them. On the pinned
   server these are the list of the namespace's executions that run and the description of the
   workflow's task queue, which this release names `factory-runtime-target-update` and v0.1.0
   names `factory-runtime-dashboard-update`; the read takes the name of the present build. The
   contract does not hold that name (part 7), so it is read anew at each release. The list of
   executions lags behind a start, so an empty one alone does not show that none is open: each
   client names the ids it sent, a start with no answer among them, and the factory reads each by
   its id as closed. The move waits for the end of every worker of the present build, seen at its
   process, with its restart held, and waits on where the factory cannot tell the end of one. The
   engine's list of the queue's pollers finds a worker that the factory did not count. It is read
   over every part of the queue and for both types of task, by the pinned server's call that item 7
   of the README's "Operating a worker" gives for it,
   as the engine's own command-line tool reads it: the factory
   waits until that list is empty, or finds each entry's process among those it stopped. It is a
   cross-check and no proof of the stop: the engine drops an entry by its age, and a process id with
   a host name can come twice, as behind a restart in a container that keeps its host name. Where
   the two can repeat, the factory waits until the list is empty. The server
   lists each poller by its process id and host with the time of its last poll, which tells no
   stopped worker from an idle one whose poll stands. It keeps one such list for each part of the
   queue and each of its two types of task, workflow tasks and activities. Where it holds the key of
   step 4, as the local stack's does, and takes the call that the worker sends it at the stop, a
   clean stop takes the worker from one part's list of each
   type within seconds, and the worker can stand in another part's, of either type, for 5 minutes
   behind its last poll there, the pinned server's default of `matching.PollerHistoryTTL`. Without
   the key, behind a call that was lost, and behind a killed worker, it stands for those 5 minutes
   in every list that holds it,
   of either type. The runtime's `updates` gives `polled_at` in its last line: the latest poll for a
   workflow task that one part's list holds, or `null`. It names no worker and no build, and a
   worker can stand in another part's list, so a `null` is a sign and no proof. Where the factory
   cannot read both the executions and the pollers, the move waits. Where the read finds an update
   open, the move goes back to step 2: one that has stopped, or that a duty left behind a resume
   on another installation, is terminated there, and for any other a
   worker of the
   present build starts once more, the one exception to the hold above, and carries the update
   to its end, and this step is taken anew. Behind the next build's first poll the same act
   holds: once each update that the next build started has ended, the next build's workers stop,
   a worker of the present build starts and carries the update to its end, and this step is
   taken anew. The namespace's allocation stands among the executions that run, for good, and is no
   open update; a worker that polls the updates' queue polls the allocation's as well, where its
   build gives the allocation a queue of its own.
4. The server holds the dynamic configuration key `frontend.enableCancelWorkerPollsOnShutdown`
   ahead of the next build's first worker, which reads it at its start and whose stop relies on
   it (README, "The worker and its stop"). A server that was started with no dynamic
   configuration file, as the stack of v0.1.0 starts it, is started again with one on the same
   database: `stack/temporal.yaml` of this tree names the file under `dynamicConfigClient`, and
   `stack/dynamic.yaml` holds the key; the factory reads there that an update it knows still
   stands, one inside the retention, by the engine's description of it by its id (README,
   "Operating a worker", item 7), which shows it ended. This tree's template reads three variables
   that the template of v0.1.0 did not, so the restart hands them to the server beside those of
   its first start: `STACK_DATABASE` and `STACK_VISIBILITY_DATABASE` hold the names of the server's
   two databases, which v0.1.0 wrote into its template as `temporal` and `temporal_visibility`,
   and `STACK_DYNAMIC_CONFIG` holds the path of the dynamic configuration file,
   `stack/dynamic.yaml` of this tree. A start that lacks one of them ends at status 1, and neither
   of the server's two lines names a variable: without the two names it says, with the two stores
   in either order,
   `Unable to load configuration: Persistence.DataStores[postgres-visibility](value).SQL.DatabaseName: zero value, Persistence.DataStores[postgres-default](value).SQL.DatabaseName: zero value.`,
   and with them and without the path its line holds
   `unable to create dynamic config client: unable to validate dynamic config: dynamic config: : stat : no such file or directory`.
   The pinned major of PostgreSQL moved from 17 to 19 between v0.1.0 and this tree
   ([docs/VERSIONS.md](VERSIONS.md)). This tree's `./check.sh` and `./check.sh stack` refuse the
   programs of 17, with the line `check.sh: initdb is of PostgreSQL 17, where the pin is 19`. A
   cluster that the programs of 17 made does not start under those of 19: `pg_ctl` ends at status 1
   with `pg_ctl: control file appears to be corrupt`, and its log holds
   `The data directory was initialized by PostgreSQL version 17, which is not compatible with this version 19.0.`
   What this tree's checks hold is 19, on a cluster that `./check.sh` makes for one run, and they
   move no cluster from one major to the next: "From v0.1.0 to v0.2.0 and back" above says how an
   installation that keeps its histories moves its cluster. Steps 2 and 3 ended every update, so an
   empty list of `updates` shows nothing of the database. The stack that `./check.sh stack` serves
   is removed at its stop with
   every history, and the stack of the next build's tree starts with an empty namespace. The
   allocation goes with the histories, so each caller of `allocate` and `allocation` stops ahead of
   that stop, as the README's "The allocation" states for a new one, and step 5 sends its first
   change. The
   namespace's description at the server (README, "Operating a worker", item 7, with its call)
   shows the key as the capability
   `workerPollCompleteOnShutdown`, which the factory reads again behind this step, ahead of the next
   workers' start; a worker says nothing of a server that lacks it.
5. The next build's program is chosen ahead of its first worker. Both builds answer to the name
   `factory-runtime` and, between two releases, to one version, so a bare name starts whichever
   program stands first on the `PATH`. The factory puts the next build's program first there for the
   worker's launcher and for each caller, or has each call it by its path. `--version`, where the
   build has it, and the worker's line at its start give the commit where the build was given one;
   two builds of one version with no commit print the same word, so the word alone proves no change
   of build. In each launcher's and caller's own environment the factory compares the file that the
   name resolves to with the next build's program: the first command prints that file's path, and
   the second prints nothing and ends at status 0 where the two files hold the same bytes.

       command -v factory-runtime
       cmp <the path that it printed> <the next build's program>

   Then the workers of the next build start, as the
   README starts one:

       factory-runtime worker --apply "sh apply.sh" --verify "sh verify.sh"

   The line is the shipped example's. An installation starts each worker in the directory, with the
   commands and the environment, and, where it has one, with the `--holders` file of the worker
   whose place it takes (README, "Operating a worker", items 2 and 4).

   Each command of an update and of the allocation moves to the next build with the workers,
   ten beside `worker`: `request`, `answer`, `transfer`, `record`, `export`, `next`, `resume`,
   `allocate`, `allocation` and `updates`; and so do each other client that step 1 held back and
   each reader of the factory's result files. The ten are this tree's: a caller moves only for a
   command that the build it moves to has. Those files carry `version` 0, which
   promises nothing from one release to the next (README, "Releases"), so a client of one build
   can refuse a result that a worker of the other writes. Between v0.1.0 and a later build a
   `completed` result and one that failed at `assignment` read alike; one that failed at
   `application` or `verification` does not. Where the later build stands ahead of the change of
   the engine's names, so that a `request` of v0.1.0 can wait for its update, v0.1.0's reader
   refuses the later build's at its
   `evidence` or its `effect`, and its `request` ends at status 1 with a line that names that
   field and no outcome. Over a failed result of a build behind that change, this tree's among
   them, no `request` of v0.1.0 waits: its `request` of the same file ends at status 1 with the
   line `factory-runtime: <path>: a file stands at the result's path`, which says that the file
   stands and reads none of its text. A later build's reader refuses v0.1.0's, which states no `effect`, and
   its `request` ends at status 3 and says that the update ended with no result of its own. So
   the factory reads a failed result of the build it leaves by the `request` of that build that
   started the update, or as a file.

   A `transfer` crosses neither way between v0.1.0 and a build behind pull request 167: v0.1.0's,
   taken by the later build's worker, ends at status 1 with a line that names the field `token`,
   and moves nothing; the later build's, judged by a worker of v0.1.0, ends at status 3 with a line
   that names the same field and says that no outcome came, at each repeat, whether the duty moved
   or not, so there the factory reads the version in the record. `answer` and `record` cross both
   ways, where both builds read the request and the worker replays the
   update. The start of a `request` crosses between two builds of one group of names alone:
   between v0.1.0 and a build behind the change of the engine's names, an update that the
   `request` of one build starts waits on that build's own queue with its first task taken by
   nobody while only workers of the other run, and lays nothing.

   **A declared change of `answer`'s statuses** (issue 333). It stands on `main` behind the tag
   `v0.2.1` and in no release. By a build that does not hold it, `v0.2.1`, `v0.2.0` and those ahead of
   them, v0.1.0 among them,
   status 0 of `answer` says that the server took the answer, and `record` tells whether it counted.
   By a build of `main` that holds it `answer` ends at 0 only where the answer counted; at 1 where the
   record refused it,
   with the reason, or where nothing was taken, as with no connection or no open update; and at 3 where
   no verdict was read, as with no worker (part 6 of the contract states each end). Once the server
   took the answer the command waits up to 15 seconds for the task that judges it and then up to 15 for
   the record; the connection and the call come ahead of those with time of their own, so no fixed
   bound holds the whole command. A caller that reads 0 as the server's taking, sends an answer ahead
   of the worker
   or bounds the command's time at 30 seconds or less is changed with the move, and one that ends the
   command by such a bound does not know whether the server took the answer; one that sends the same
   command
   again behind a 3 sends a second answer. A call that was lost, with no word of whether the server took
   the answer, ends at 1 by a build without the change, and by one with it at 3 unless its answer is
   found in the update's history. The
   signal's payload is the same, so `answer` of either
   build reaches a worker of the other, where that worker replays the update, and that of the build with
   the change reads its verdict from the record that the other's worker gives. Two limits hold there. An
   update that began under a build ahead of issue 236 can show an answer's entry at another task's time,
   also under a worker of a build with the change, and `answer` can then end at 3. And across two such
   builds an answer that
   another client sent with a field stated twice can stand ahead of an equal one in the same task: the
   command of the build with the change can then name as counted an answer that the other's worker
   refused beside an equal one that it counted.

   A reader of a read-out or of a checkpoint moves with the workers as well. Between a build
   whose entries of `instructions` state an `outcome` and one whose entries state none, `record`
   of either writes the read-out that a worker of the other returns, byte for byte; `export` and
   `next` refuse the other's at status 1, with nothing written and a line that names the field
   `instructions` and in it, on the build that writes no `outcome`, ``unknown field `outcome` ``,
   and on the build that writes one, ``missing field `outcome` ``. `resume` refuses a set whose
   entries state no `outcome` with that second line, ahead of any connection and with nothing
   started. A build that bounds an
   answer's name refuses at `answers`, by the same two commands and by `resume`, a text of a build
   that does not where it holds an answer in a longer name. v0.1.0 has none of the three
   commands. So a duty is exported, and its checkpoint read
   and resumed, by the build whose worker reads it out. A set whose request holds `tell` is read
   and resumed by a build that knows the field; an earlier build refuses the record at its request.

   Where the move left the namespace with no allocation, the requests that the new one is to count,
   those with `tell`, stay held until the next build's first `allocate` stands at version 1, since a
   duty accepted ahead of it is counted only once its summary changes. No change that was formed
   against the earlier allocation is sent, whatever its end. Where that allocation had ended and the
   engine still kept its run, its callers stop ahead of the end of the namespace's retention: from
   that end the id is free, and a waiting change that expects 0 would start the new allocation. An
   allocation that stayed on its own
   queue needs no new first change.

6. Behind it read the first update that the next build carries: its result and, by `record`, its
   record, whose `versions` and `actions` say who held the duty and what ran at the target. Step 2
   ended every update, so the first is one that a caller sends once the hold of step 1 is lifted, or
   one that the factory sends for the purpose under an id, a result's path and deadlines of its own.

The rollback is the same order with the two builds' parts exchanged: no update that the next
build started stands open ahead of the earlier build's first poll, and behind it the first
update that the earlier build carries is read the same way. On the way back to v0.1.0 step 4 meets
the mirror of its PostgreSQL: the tag's `./check.sh stack` on a host with the programs of 19 ends
with `check.sh: initdb is of PostgreSQL 19, where the pin is 17`. A worker that was killed, or that
ended by another cause, leaves its updates open until a worker of the namespace runs: a worker of
the build that started them starts again and carries them to their end ahead of the move. A read can
be such a cause. On the updates' queue, the first `record` or `export` whose question reaches this
build's worker for a workflow run of a type that the build does not hold, once that run's first task
has completed, ends the process at status 1 with the line
`factory-runtime: the worker stopped: workflow activation processing failed`. Behind issue 297's
change, which `v0.2.0` and `v0.2.1` do not hold (step 3), that line names the run:
`factory-runtime: the worker stopped: a read reached run <run id>, whose workflow this build cannot
create; a worker of the build that started that run serves it, and the engine names the run's
workflow and type: workflow activation processing failed`. On the allocation's
queue the worker says that it serves the allocation no longer and goes on with its duties. A
`transfer` to such a workflow run ends at status 3 behind its 15 seconds with no outcome and ends no
worker. A workflow run of an update whose input the build does not know is no such cause under a
build of `main` that holds the change of issue 292, behind the tag `v0.2.1`, a payload that the
library takes as a reference to its external storage aside: `record` and `export` of it end no
worker of that build, and for a carried record each ends with the line
that says so ("Two builds that share one queue" above). Each script
a worker starts is the leader of a process group of its own. A later build's worker kills
that group at the script's end and at its 60 seconds; v0.1.0's kills it at the 60 seconds alone,
so a process that a script left behind its end runs on; and behind a killed worker nothing ends a
script it started. A later build's worker also sends SIGKILL to the group of a script whose output
passes a bound, which part 5 of [docs/contract/v0.md](contract/v0.md) states and v0.1.0 does not
have. So ahead of a move from v0.1.0, as behind a killed worker of any build, the
factory sees that no script and no process that a script left still runs. A script that runs on
behind a killed worker leads its process group; a process that a script left keeps that group,
whose leader has ended; each has the worker's working directory, unless it or its script changed
it, and its parent is that script, the host's first process or the nearest reaper. The factory
lists its user's processes with their parent, group and working directory, by
`ps -o pid,ppid,pgid,args -u <user>` and, for each process id of that list,
`readlink /proc/<pid>/cwd`, and accounts for those
of both kinds; one that changed both shows as neither, so where the factory cannot account for
every script that a worker started, the move waits.

## A factory's own acts

The runtime runs none of these: holding back the assignments of a target and its requests
across the move; ending each open update, by an answer, by its deadline or, where step 2 has it,
from outside; reading at its engine that no update stands open on the workflow's queue and that no
worker of the build it leaves polls it; seeing ahead of a move from v0.1.0, and behind a killed
worker of any build, that no script and no process that a script left still runs; stopping and
starting the workers on its hosts, and moving its clients and the readers
of its result files with them; reversing a handoff to its existing path; and the export of a
duty at a safe pause, whose checkpoint [docs/MIGRATION.md](MIGRATION.md) states.
