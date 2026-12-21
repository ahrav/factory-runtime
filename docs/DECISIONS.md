# Decisions

An entry is a heading with its date (UTC) and its subject, then `Decision`,
`Reason` and `What would change it`; entries stand oldest first; a later entry
that changes an earlier one names it, and the earlier one stays as written.

In these records "the owner" and "the project's maintainers" are the people
who hold the repository, never an agent run.

## 2026-12-20: The first increment and what waits behind it

**Decision:** the project builds first its foundation (its records, the pinned
stack, one command for the checks) and one dashboard update from request
through assignment, application, independent verification and the reply, on
real local Temporal and PostgreSQL, finishing when the lead stops. Behind it
wait, in the order of what builds on what: the duty contract (one record a
duty, transfer of authority, stable ids, adapters), the checkpoint and
scaling, verification depth, performance figures, and the first release.

**Reason:** the first increment builds what the others share, and the duty
contract is specified against working code.

**What would change it:** a first outcome that cannot run on the local stack.

## 2026-12-20: The pinned stack, and the local stack as processes of the caller

**Decision:** Rust 1.99.0, the Temporal Rust SDK 1.4.0, the Temporal server
v1.32.4 from its release archive held to its sha256, and PostgreSQL 17; one
command starts the server and a PostgreSQL cluster as processes of the caller
on the loopback address, with no container runtime, no root and no system
service, and stops and removes what it started.

**Reason:** building, testing and running the example need no cloud account
and no Kubernetes.

**What would change it:** a support statement of Temporal that excludes the
PostgreSQL major.

## 2026-12-20: The license: MIT as a working assumption, applied by the first release

**Decision:** no license file enters ahead of the first release, and
`publish = false` stays in `Cargo.toml` until then; the first release's change
lands the file `LICENSE` with the MIT text and the `license` field of
`Cargo.toml`, unless the project's owner has named another license by then.

**Reason:** the owner names the license; MIT is the license of the Temporal
server and of the Temporal Rust SDK.

**What would change it:** the owner's word.

## 2026-12-20: The live step of the first outcome is set aside

**Decision:** the first outcome is delivered as the runnable local integration
with a plain file as its dashboard target; the README is to record the
outstanding live step, and the example's result is to read live adoption as
`pending`.

**Reason:** the work that builds the runtime holds no live access to a factory
dashboard, and the runtime authorizes none of its own uses.

**What would change it:** the adopting factory's own check granting one live
target for a pinned release.

## 2026-12-20: A change of the tracker keeps its approval gate

**Decision:** the Mutation Gate of `docs/agents/issue-tracker.md` holds over
"Don't ask" in the section "Ownership and autonomy" of `AGENTS.md`, as that
file states it.

**Reason:** the gate is the narrower rule, and an issue is public text that an
edit does not take back.

**What would change it:** the owner's word.

## 2026-12-20: What "CI is green" means while no hosted check runs the project's checks

**Decision:** "CI is green" in `AGENTS.md` means three things at the pull
request's head: the checks the README names have passed, with each command and
its result in the pull request's body; a party other than the change's author
has run those checks at that head and recorded the result on the pull request;
and every hosted check reported on that head has passed. A passing secret scan
alone is not that.

**Reason:** no workflow in this tree runs the README's checks, so their
results come from runs at the head, which the pull request records.

**What would change it:** a hosted check that runs the README's checks on each
pull request.

## 2026-12-20: The spend record stands outside the repository

**Decision:** `docs/SPEND.md` holds the limit and the rule for a commitment.
The record of what is provisioned and of its cost stands with the project's
maintainers outside the repository, and this holds over the words
"in docs/SPEND.md" of the section "Ownership and autonomy" of `AGENTS.md`. An
agent reads the current total from the maintainers' record before it commits
to a cost, and commits to none while it cannot read that total.

**Reason:** every text of the repository is public, and a limit that nobody
can read binds nobody.

**What would change it:** the owner's word.

## 2026-12-20: Where the roadmap stands

**Decision:** until the repository holds a roadmap file, the entry
"The first increment and what waits behind it" and the entries that change it
are the roadmap that `AGENTS.md` names.

**Reason:** `AGENTS.md` names a roadmap among the records to keep current, and
the tree holds no file of that name.

**What would change it:** a roadmap file in the repository.

## 2026-12-20: A cost is reserved before it is incurred

**Decision:** this entry changes "The spend record stands outside the
repository". It takes nothing from that entry and only narrows what an agent
may do under it: reading the total reserves nothing, and before it incurs a
cost an agent also meets the rule for a commitment as `docs/SPEND.md` states
it, with the reservation on the maintainers' record, or incurs no cost.

**Reason:** two runs that read the same total can each commit against the
same balance.

**What would change it:** the owner's word.

## 2026-12-20: Every step of the tracker contract that asks the user holds

**Decision:** this entry changes "A change of the tracker keeps its approval
gate". It takes nothing from that entry and only narrows what an agent may
do under it. "That file" in that entry is the tracker contract,
`docs/agents/issue-tracker.md`. Every step of that contract that asks for the
user's approval, answer or confirmation holds as the contract states it,
over "Don't ask", over "Make decisions yourself" and over "Don't stop to
offer options, ask whether to continue, or list what remains" in the section
"Ownership and autonomy" of `AGENTS.md`, whether or not a create or an edit
follows the step. At such a step an agent stops, reports what the contract
says to report, and makes no choice in the user's place, also in a run that
nobody attends. Who the user is, the contract says: this entry names no
approver.

**Reason:** the earlier entry names the Mutation Gate alone, and the section
tells its reader not to stop and not to ask.

**What would change it:** the owner's word.

## 2026-12-20: The independent run has passed, and every expected check is present

**Decision:** this entry changes "What "CI is green" means while no hosted
check runs the project's checks". It takes none of that entry's three
conditions away and only narrows what an agent may merge under it.

The party other than the change's author is a person, or a run that the
change's author neither started nor instructed, itself or through another.
It records its result on the pull request under an identity other than the
author's. All the checks the README names passed in that party's run at that
head, so a failure of such a run that stands blocks the merge, whatever the
author's own run shows.

Every hosted check and every commit status reported on that head has passed,
and every one expected there is present and has passed. Expected are those
that the repository's settings, its workflows and its review process call
for on a pull request's head, the hold of a review among them, whether or
not each has reported yet. One that is absent or pending has not passed, and
where a merger cannot tell what is expected, the head is not green. Both
conditions, on the reported and on the expected, are read again immediately
before the merge.

**Reason:** the earlier entry's words could be met by a second run that the
author starts and instructs, by a recorded failure, and by a head on which
an expected check had not yet appeared.

**What would change it:** a hosted check that runs the README's checks on each
pull request.

## 2026-12-20: What an entry of this file may hold over in `AGENTS.md`

**Decision:** an entry of this file holds over words of `AGENTS.md` only
where it names those words and either narrows what an agent may do under
them or, over the words "in docs/SPEND.md" alone, says that the record of
what is provisioned and of its cost stands with the project's maintainers
outside the repository. Where an entry narrows what an agent may do and
names no words, it keeps its force. No entry, whatever it says of itself
or whatever meaning it gives a word, raises the spend limit, permits an
act that either of the two limits listed under "Hard limits" forbids,
takes that record into the repository or into a public text, or takes from
what the entries that stand before it ask of an agent that merges,
deploys, works on the tracker or incurs a cost; an entry has no force
where it would. Keeping that record with the maintainers outside the
repository is no such act. The owner's word alone lifts a bound of this
entry, save its two bars on the limits, or a condition that an earlier
entry asks of an agent at one of those four acts, and the entry that
records it names a place, no text of a run, where a reader finds it. An
entry that claims that word and names no such place has no force, and a
later entry without that word adds to these bounds and takes none away.

**Reason:** agents write this file. With no bound, an entry that says it
holds over `AGENTS.md` could outrank the hard limits. A bar on every entry
that holds over the hard limits would take the force from the entries on
the spend record and on the tracker's gate, where it is read to bar them.

**What would change it:** the owner's word.

## 2026-12-20: A command is stopped at its attempt's timeout, and a stopped worker waits for its commands

**Decision:** the worker kills the process group of an applier or a verifier
that has run for its attempt's 60 seconds, and on SIGTERM or SIGINT it takes
no new task, waits for the activities it runs, reports them and ends at
status 0. Each command starts as the leader of a process group of its own.
The application keeps its one attempt, and the reply keeps no timeout of its
own. This changes the first increment's earlier statement that the runtime
stops no process.

**Reason:** a command that hung kept its activity slot of the worker until it
ended. The worker holds 100 slots by the SDK's default, and with none free it
starts no reply, so `request` waits with no end. A worker ended at the signal lost the outcome of an
application it had started, and the update failed at `application` behind a
target that the applier, left running, had changed. With the commands bounded,
a slot comes free by itself, so the reply needs no timeout, and one would
fail an update that waits for a worker.

**What would change it:** a milestone that counts attempts in the workflow by
a heartbeat, which can stop a command at the request's deadline as well, or a
command that needs a step of its own ahead of its end, which asks for SIGTERM
and a wait ahead of SIGKILL.

## 2026-12-20: A request has one form and one reader

**Decision:** wherever the runtime carries a request between its processes, it
carries the request file's absolute path and its text, as the file gave them:
the workflow's input and each activity's input. The command, the workflow and
each activity read that form by one reader, `Request::parse`, which states
every rule of a request's values once and reads no file, no clock and no
working directory. `Request::check` and the serde form of the accepted request
are gone. `Request::check_paths`, which resolves paths in the file system,
stays outside the reader, behind it in the command and in each activity.

**Reason:** with two forms, the accepted request's serde form carried no
`version` and a second copy of the rules held it, and a rule held by one copy
alone was lost to the other. The text keeps its `version`, so the version and
every rule travel with the request, and a replay reads what the first run read.
The price: the file's text stands in each payload of the workflow's history.

**What would change it:** a request whose text is too large to stand in each
payload of the history.

## 2026-12-20: The benchmark's command and the seam of `./check.sh`

**Decision:** the one benchmark of the project is `./bench.sh`, defined in
`docs/PERFORMANCE.md`. It hands `cargo bench --locked --bench workload` with
its arguments to `./check.sh`, which, given arguments, runs them as one
command on the stack it started, in place of the ignored tests, with
`TEMPORAL_ADDRESS`, `FACTORY_RUNTIME_SERVER_PID` (the server's process id) and
`FACTORY_RUNTIME_CLUSTER` (the cluster's directory), and with the scratch
directory as its `TMPDIR`, so the teardown removes the command's files also
behind an interrupt. The script's status is
the command's, then the check that the server still runs behind it, then the
teardown's. With no argument `./check.sh` is the gate as before, and the gate
never runs the workload.

**Reason:** one definition of the stack serves the gate and the measurement,
and a figure measured on another stack would describe another system.

**What would change it:** a change whose subject is the stack's own steps.

## 2026-12-20: The record's read-out at version 0, and the verifier's two items

**Decision:** the update's record reads out as one JSON object of `version`
0, `Record::read_out`, with the fields of the parent specification's table
(D1) in its order: `request` (the carried form, the file's path and text),
`accepted_at`, `state` (`held` or `closed`), `holder`, `authority_version`,
`versions`, `successor`, `target_revision`, `open`, `instructions`,
`answers`, `actions` and `result`. A field that holds nothing is left out;
each time is RFC 3339 in UTC to the millisecond, formatted by the crate's own
calendar arithmetic with no new dependency; each list keeps the order of its
events. The read-out is a function of the record alone: `open` and
`target_revision` are read from what the record stores, and `result` stands
once the reply wrote it, as `UpdateResult::of` builds it for the reply. The
version 1 entry takes `accepted_at` as the moment the record took it, since
the acceptance has no task time of its own. The holder is stored: the
successor from the task of the duty's timer, or from the task of the
successor's answer that counted where that task came first. Every answer
read is kept, `counted`, or `refused` with its reason; an action entry
stands for one activity with the engine's retries inside it. In one task the
end of a laying that stands comes first, ahead of the request's timer and the
answers, so the record lists
an instruction its holder answered at once; a laying that ends behind an
answer that counted in an earlier task, or behind the handoff, is left to
run and listed nowhere. A query named
`record` returns the read-out, and `record --request <id> --out <file>`
writes it through a new file and a rename, with a call timeout of 15
seconds, the parent's call timeout of `transfer`.

The example's verifier reads the dashboard into a copy of its own, and its
evidence ends with `- revision: <SHA-256 of that copy>` and, where it
passes, `- found: present`, or, where no line ends with the request's
marker, `- found: absent`; it states no finding for any other reading. The
verification's activity returns both items inside its value, and a failure
carries them in its details, as it carries the evidence's path.

**Reason:** the read-out is what M3's checkpoint reads and what a reader of
a duty is told, so it states the workflow's own state and nothing taken at
the read: two read-outs with no event between them are equal byte for byte.
A finding of three values keeps a target the verifier could not read from
reading as `absent`, behind which U4 applies again. The read of one copy
keeps the revision and the finding about the same bytes. The price: the
walk of `tests/transitions.rs` keys its records by their read-out with no
`answers`, and runs some 5 seconds longer.

**What would change it:** a reader that needs a time with no task behind it,
or a record whose read-out outgrows a query's payload.

## 2026-12-21: The update's control is a transition function, and the workflow its driver

**Decision:** the dashboard update's control is one record and two pure
functions in `src/update/record.rs`: `transition` gives the record behind one
event at the task's time, and `open` names what a record keeps open (its
timers with their due moments, the laying, the awaited answer, the stage's
activity, the reply). Neither reads a clock, a file or an engine. The
workflow's state is the record, which `transition` alone changes; the
workflow starts what `open` names, hands each answer and each end to the
record with the task's time, and waits for nothing else. The events of one
task apply in one written order, the order in which the first increment's
workflow polled its branches. The answers of a task wait in a list that the
same task empties, since the engine runs a signal's handler ahead of the
task's other events; the list is empty at every wait, which an assertion
holds where the workflow waits. `tests/transitions.rs` walks every order of
events that `open` lets reach an update and holds the first increment's rules
at each step.

**Reason:** what an update keeps open has one owner, a function of its
record, so the checkpoint (M3) is a reading of the record, and the model of
the transitions (M5) and the walk read the same two functions the workflow
runs. The price: 659 changed production lines under `src/` and 746 test
lines (510 of the walk, 236 of the driver's own stack cases), against the
milestone's bound of 650 and 500.

**What would change it:** an engine whose histories, read as the kinds of
their events and what names each command, a driver of the two functions
cannot keep equal to those of the workflow it replaces.

## 2026-12-21: A comparison keeps the trees of three base arms

**Decision:** `./bench.sh --against` keeps under `bench/` of the cache
directory the trees of 3 commits, each with its build: the one it compares
against and the 2 compared against last before it. Each comparison marks its
tree as used and removes the older ones without crossing a file system. A
directory there whose name is no commit's stays, and a tree that does not go
is named while the run goes on. This changes the first definitions of the
benchmark, under which every tree and its build stayed.

**Reason:** each tree holds a release build of the runtime with its
dependencies, one more for every commit compared against, and nothing removed
one. The builds stay apart, one in each tree: one target directory for every
base arm would hold one worker binary for all of them, so a comparison that
runs beside another would change the binary the other's arm runs. Three trees
hold the base a pull request is compared against, the base behind it once the
base branch has moved, and the base of a comparison that runs beside.

**What would change it:** a host where three builds are too many, or work that
compares against more than three commits by turns, which builds one again at
each turn.

## 2026-12-21: An update is started and answered by one library call each

**Decision:** `workflow::start` and `workflow::answer` of the library hold the
start of an update and the signal of an answer. The binary's `request` and
`answer` and the workload of `./bench.sh` call them, and none states the
start's options or the signal for itself.

**Reason:** `docs/PERFORMANCE.md` says an update of the workload starts as
`request` starts it, and the harness held a copy of that start and of the
answer's signal. A change of `request` would have left the copy behind with
no test failing, and both arms of a comparison would have run the old start.

**What would change it:** a start that the command and the workload have to
make differently, stated in `docs/PERFORMANCE.md`.

## 2026-12-21: An end that names a file stands behind the syncs of that file and of its names

**Decision:** the runtime holds to the least that `fsync(2)` promises: a
file's content is durable once that file was synced, and a name once the
directory that holds it was synced behind the name's creation; a sync that
returned 0 is taken as kept. Ahead of an activity's return it syncs what the
end asserts: a stage's evidence, then each directory from its attempt's up to
the result's; each directory from `assignments` up to the result's, then the
instruction's publication; the result's publication; and, where the attempt
created the result's directory, each level above it up to the deepest that
stood. One helper holds every sync, and a sync that fails fails its attempt
with the path named. The example's verifier syncs the dashboard with
`sync FILE` of GNU coreutils 8.24 or later ahead of its one read.

**Reason:** an end reported to the engine is the first durable record that
names a file, and a worker started again acts on it. A model that takes no
more than `fsync(2)` promises holds on each host and file system that keeps
that promise, beyond the one the tests run on, where a stronger reading of
one file system would not.
The cost, one update of the shipped example from the start of `request` to
its end with the owner answering at once, 5 runs of each by turns on one
local stack (debug builds, XFS): a median of 131 ms (127 to 138) with the
syncs and 119 ms (118 to 127) with this change's syncs taken out, the
verifier's among them; an outside read had put the ordered syncs at 7 to 8
ms on an update of 117 ms.

**What would change it:** a file system or a host whose sync promises less
than `fsync(2)` states, an update whose syncs cost more than its budget once
M6 sets one, or a test that cuts power and shows a state the model does not
allow.

## 2026-12-21: An update's next task behind its worker's end, by two of the engine's timers and the worker's polls

**Decision:** the worker's options set the wait of a workflow task on the
worker's own queue (`sticky_queue_schedule_to_start_timeout`) to 1 second,
where the pinned SDK's default is 10, and hold 20 polls for workflow tasks,
where the SDK's default holds 5; the update's one start sets the workflow
task's timeout to 2 seconds, where the engine's default is 10. Each is a
constant of the code with its reason, a working value that the maintainer
adopts or sets otherwise; no command-line option and no environment variable
sets one. Both waits stay the engine's: two settings of its own timers, and
no scheduler, timer or store of the runtime's. Both timers run from the
task's scheduling or its start, so 1 and 2 seconds, as 10 before them, are
upper bounds on what an update's next task waits behind a worker's end: 1
where the task stood on the ended worker's own queue, 2 where the engine had
handed it to that worker. Neither value authorizes a use of the runtime.
The 20 polls go beyond the two values the issue's body names and its line
that leaves the pollers out: a ruling on this issue leaves the polls for
workflow tasks to be measured and taken or left, with their cost at rest,
and the maintainer adopts them or sets the SDK's again.

**Reason:** the workload's first baseline named the limit in the runtime's
own options: behind a kill, an update's next task waited out the SDK's
default on the killed worker's own queue, which the worker did not set; and
a worker stopped by SIGTERM over a task the engine had handed it ends at
status 0 without giving the task back, so the update stood until the
engine's task timeout, and an answer sent inside a short duty was read
behind the duty's end and refused. The trades, each stated where the
change was measured: the engine's timer does not ask whether the worker
lives, so a task that waits longer than 1 second on a busy worker's own
queue moves to the task queue as well. With the SDK's 5 polls, 1 of which
serves the task queue, a burst of thousands of duty deadlines due together
was then handed out mostly by that one poll and ended later than at the
base; with 20 polls, 4 serve it and the burst ends sooner than at the base,
and the idle comparison read `inconclusive` in every figure. Past the
stack's limit tasks move all the same, and the cost under saturation is not
measured. A task that a worker holds longer than 2 seconds, as the replay
of a long history behind a restart can, times out and is tried again; the
SDK extends a task only while a local activity runs, and this workflow runs
none, so the update goes on where a replay fits inside the 2 seconds on its
host, and stands, every attempt timed out, where every replay outlasts
them. One run of an update that keeps nearly the most answers the engine
takes went on behind a restart, behind such a timeout. The comparisons
count updates and not the timeouts of workflow tasks, so a healthy run sees
such a timeout only through its latency. The 2 seconds hold for the updates
this build starts, and one started by an earlier build keeps the engine's
10; the 1 second holds where the worker that ended was of this build, which
sends it with each task it completes, and behind a worker of an earlier
build a task waits the SDK's 10. Measured, by runs whose figures stand in
the pull request's body alone: the recovery scenario, a healthy load, a
stop over a task in the worker's hands, a burst of duty deadlines due
together, the idle cost, and one restart of an update that keeps some
10,000 answers. Not measured: the cost under saturation, the load at which
the first bound fires and the size of a replay that passes the second as
the values move, and counts of polls other than the SDK's and 20 beyond
one trial. A stopped worker still gives no task in hand back; issue #87
holds that, and its registered case expects the failure until then.

**What would change it:** a healthy run whose tasks time out under the
shorter bounds, a replay that does not go on behind a restart, a burst or a
load that reads slower than its base, an SDK or a worker whose stop gives a
task in hand back, or the maintainer's other values.
