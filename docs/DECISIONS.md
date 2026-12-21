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

## 2026-12-21: A transfer is one update, and one task reads in one order

**Decision:** a duty's authority version, 1 at the acceptance, changes by one
step of the record, which takes the next version and names its holder.
`transfer --request <id> --to <name> --expect <n>` sends one workflow update,
`transfer`, whose id is `transfer-<n>-<name>`, so the same command again
returns the first outcome. Its validator refuses at the door what the record
refuses as the earlier messages of its task left it (another version stands,
the duty is closed, `<name>` holds it or is no id of a request's form of at
most 200 bytes), which leaves no event, except a transfer that expects the
version a due handoff would take, which it lets through for want of the
task's time; its handler, a plain function with no wait, reads its own
task's deadlines, compares again and raises the version in the same step, or
refuses by value: `Record::transfer` owns that verdict for the handler and
for the walk. The limit of that door: a transfer that expects the next version
where no handoff comes in its task is refused by value, and that refusal stays
its id's outcome; the caller reads the record and sends a transfer that
differs in the version it expects or in the name. The command ends at 0, at 1 with the reason or where the server
holds no open update of that id, and at 3 where no outcome came: its call
timeout of 15 seconds passed, a working value, since a task can wait 10
seconds on the sticky queue of a killed worker, the SDK's default and no
lower bound on every call, or the call ended with another error. The
deadline's handoff is the same step with the cause `deadline`, made once by
the first task at or behind the duty's deadline that finds the assignment
open and another holder than the successor.

A task reads in this order: the request's deadline and a handoff that is due,
both by the task's time whether or not a timer's end stands in the task; then
its answers, its transfers, and last the ends of what the record keeps open.
A laying that stands is listed in the record's instructions whichever comes
first in its task, its end or a message that moved the record on: the record
keeps the laying it stopped naming with the task's moment, and that laying's
end in the same task lists its instruction and changes no control; so
`record::task` reads such an end first and the driver behind the handlers,
with one outcome. `record::task` writes that order and `Record::reckon` the
deadlines, and the first task follows it as every other does; the driver
starts in the first task what the record as the acceptance left it names at
that task's time, so the owner's instruction is laid also where an answer of
that task counts. The driver tells one task from the next by the task's time:
were two tasks ever to carry one time, the record would lack the entry of a
laying in its list of instructions, and nothing of the control. A timer wakes the workflow and
decides nothing, and takes a cancellation token of its own, so a cancel
request ends no deadline. The engine runs a task's signal and update
handlers ahead of the workflow's own code, in the order of the task's jobs,
and a task's signals stand ahead of its updates there: the server sequences
an update behind the history events of the task that takes it, and a replay
rebuilds the updates from the events behind those. So each answer and each
transfer is judged in its handler at the task's time, and the driver hands
the ends to the record behind them.

The answer's signal takes the raw payloads: one JSON payload of an object
with a string `name` and, where given, a whole-number `authority` is an
answer, its other fields passed over whatever their values, and any other
input, of any encoding, is an answer in nobody's name, kept `refused` with
its reason. The one input that still fails a task is a payload the SDK takes
as a reference to external storage, which it refuses while it decodes the
task, ahead of every handler; `docs/TRUST.md` holds who may reach the
server. The `transfer` update
decodes an object of `to` and `expect`; an input it cannot decode is rejected
by the SDK ahead of the validator, leaves no event and fails no task, a
reference to external storage aside, as for the answer.

An answer is judged by the parent's D3, whose rules its reasons name in this
order: the duty is closed, the answer names nobody, it is another's name than
the holder's, it names another version than the present one, or it names none
where the present version is not the first its name holds. It counts
while the assignment is open, in the holder's name, under the present
version, or with no version while that version is the first its name holds.
A transfer over an open application or verification names the holder and
leaves the stage as it is: no answer counts there, and no handoff is made.
This reads D3's "none has counted under the present version" more narrowly
than its words, on purpose, as the lead ruled: the wider reading opens a
second application over one that is still open, and nothing fences the
target until issue 29's unit and nothing reads it until issue 30's, which own
what a new holder may start over an application of unknown end. So a transfer
in one task with the application's end starts no second application, and the
application's end still counts.
An instruction is laid for the holder the record names, also a name the
request does not hold, with `- authority: <n>` and an answer line with
`--authority <n>`; a laying replaces a standing file only where its bytes are
exactly this request's own instruction for that holder at a lower version,
and is refused by any other, one of a higher version among them, the layings
of one name taking turns under a lock of its directory.

The accepted cost (D3): an answer sent in time is refused where no worker ran
across the duty's deadline, since the first task behind it hands the duty on
ahead of the answer.

**Reason:** a compare and a raise in one step of one handler, with no wait
between them, let exactly one of two transfers that expect one version
through, and the handoff as that step leaves the record a reader can trust:
who holds the duty and under which version. A deadline read by the task's
time keeps an end in a late task from passing its stage, and the ends last
give one outcome for one set of events whatever tasks they fall into. The
price: 882 changed production lines under `src/` against the ticket's bound
of 450, and the walk of `tests/transitions.rs`, which now delivers transfers
and answers by version, runs some 60 seconds longer.

**What would change it:** an engine that hands a task's updates over ahead of
its signals, which would read a transfer ahead of an answer of its task; or a
target that installs the version, which adds the state `moving` between the
raise and the holder's actions.

## 2026-12-21: The target admits by version, in one step with the change

**Decision:** the target refuses a former holder's action by the version alone
(the parent's D4). Every instruction to the applier states the authority
version in `- authority: <n>`; one with no change is an install. The target's
side keeps, for each request id, the highest version it admitted, none
reading as 0, and under one mutual exclusion compares, refuses a lower
version at status 3 with evidence of both versions and the target unchanged,
stores the version, and makes the change unless the target holds that
request's change already. The applier's command installs each version a
transfer or the handoff takes, ahead of anything else under it: until the
install has returned the duty is `moving`, no instruction is laid, no answer
counts and no application starts; its return makes the duty `held` where the
version is still the record's, and the version's entry states that moment.
An install with its attempts spent leaves the duty moving to the request's
deadline, unless a transfer or the handoff takes a further version first. A
refusal is recorded `refused`, as the engine's non-retryable
failure, and one under the present version fails its stage.

This changes the entry above, "A transfer is one update", on one point: a
transfer over an open application no longer leaves the stage as it is. That
entry read D3 narrowly, as the lead ruled, while nothing fenced the target and
left to this unit what a new holder may start over an application of unknown
end; with the fence in place D3's words hold, as the lead confirmed for this
unit. Between this unit and the close's, a second application behind an entry
of unknown end relies on the applier's own look at the target ahead of its
write (the shipped applier looks under its lock); the close puts a read of
the target ahead of it. The
application is left to run, its entry ends `unknown` and its later end
counts for nothing, and the stage goes back to the assignment of the new
holder, who answers under the new version. A transfer over an open
verification does the same with it, so nothing of a former version closes
the duty ahead of the new version's install (panel finding C11). The
duty's deadline is read once by the first task at or behind it over any open
stage, and hands the duty on only where that task finds the assignment open,
so an application that gives way to an assignment behind that deadline meets
no handoff.

One departure stands until the next unit (U4), which reads the target behind
an entry of unknown end and owns the close: a result that fails at the
assignment behind a transfer over an application or a verification names
that stage and no `answered_by`, as the
result's format asks today, where D6 would name the application and the
holder whose answer counted last; the change can stand at the target behind
such a result. An install left open at a close keeps its
entry `open`, as an application does at the request's deadline.

The example's applier keeps one file `<id>.authority` a request beside
`dashboard.md` and takes `flock` of `dashboard.lock` beside them for its
whole run: its look for the request's line and its append, which stood in two
steps, moved under the lock with the compare and the store. The store writes
a new file, syncs it, renames it into place and syncs the target directory,
under the lock and ahead of the applier's return, a failed sync failing the
applier, so a version the record shows as installed is one the disk holds.
Weighed against `flock`: a lock made by `mkdir`, which needs no program
beyond POSIX but stays behind a killed holder and holds every later applier
out; and a rename of the stored file with no lock, which leaves the look and
the append in two steps. `flock` of util-linux is the one program the example
adds, and the kernel releases its lock once no process of the holder holds
the file open. The new version is written and synced by `dd conv=fsync`
through one descriptor.

The walk of `tests/transitions.rs` now delivers each install's and each
application's three ends by the runner's report, and reaches 11,897 records
where it reached 3,367; `serde_json` is built at full optimization in the
dev profile, which takes that run from 135 to 99 seconds.

**Reason:** a version that the target learns ahead of the successor's first
instruction leaves no window for the former holder's write, and a compare,
a store, a look and a change under one lock that dies with its holder keep
both the version and the change exact under a killed applier, two requests
and a late action, with no workflow in the path. A refusal by version alone
needs no clock and no state of the runtime at the target.

**What would change it:** a second target, which keeps its own stored
version and mutual exclusion; or a party other than the worker's user
inside the target's directory, which docs/TRUST.md leaves outside this
increment.

## 2026-12-21: The update counts its attempts, reads before it retries or replies, and closes behind a fence

**Decision:** an install, an application and a read of the verifier each run
as one engine attempt under the start-to-close bound of 60 seconds and a
heartbeat timeout of 3 seconds, with no retry of the engine's (the parent's
D5). The activity heartbeats each second from a thread of its own while its
process runs, and the worker sends each heartbeat within that second. The
record counts up to 3 attempts of each kind under an authority version, a
read's behind the latest application, and opens each attempt as an entry of
its own, which the driver starts by its number. An entry ends once:
`completed`, `refused` or `failed` by the runner's report, or `unknown` with
the reason where no report came (its bound passed, the runner stopped an
application there, its heartbeat missed, it never started, or the duty moved
or ended while it was open); a later end counts for nothing. This changes the entry
"A command is stopped at its attempt's timeout" on one point: the
application no longer keeps one attempt, and a run that the worker stops at
its 60 seconds ends `unknown`. An activity syncs the data of the evidence file
it names ahead of its end; the file's directory entry is issue #17's. Laying
an instruction and replying are the workflow's own writes
and keep three engine attempts each.

Behind an application of `failed` or `unknown` end, the next action on the
target, once no install is due, is a read (E1): one that finds the change
present completes the update with no second application, one that finds it
absent alone lets a further application start, and one that finds neither
(another status, no evidence, no finding, no report) is read again while the
attempts allow. An application of unknown end whose version no later
version's returned install fences can still write behind a read of absent,
so no further application starts behind it: the duty closes instead, and the
close's read alone is final. A read finds the change present where the verifier passed
and its evidence states `- found: present`, and absent where it failed and
its evidence states `- found: absent`. A refusal is judged ahead of that rule
and fails its stage at once. Where the duty ends, at the request's deadline
or by spent attempts, a refusal or a failed laying, behind such an
application, or with no read behind the
latest application that found the change and over an action that is open or
an application of unknown end, it is `closing` (E2): the record takes the
next version with no holder, its install runs, then a read, each in one
attempt inside 5 seconds from its schedule, and the read fixes the result;
an install or a read that does not return inside that bound leaves it
`unread`. Until the reply has ended a transfer is refused as closed and an
answer is recorded as refused.

A result that failed at `application` or `verification` carries `effect`
(D6): `applied` or `absent`, with the evidence of the read that found it so,
or `unread` with none; the reader and the writer refuse every other pairing,
at `version` 0. `assignment` is the failed stage only where no application
started, and a result that names a later stage names `answered_by`, the
holder whose answer counted last. A change found behind the deadline leaves
the result `failed` with `applied`.

This ends the departure that the entry above, "The target admits by
version", left to this unit, and changes that entry on two points. A result
behind a transfer over an application names the application and
`answered_by`, and an install or a read left open at the duty's end ends
`unknown`. A second application behind an entry of unknown end no longer
rests on the applier's own look: the target is read ahead of it once the new
version's install returned. And a transfer over an open verification ends
the verification's entry `unknown`, so nothing of a former version closes
the duty ahead of the new version's install (panel finding C11), but leaves
the stage at the verification: once the install returned the target is read
again under the new version, with no second answer and no second application
of a change that an application completed.

The walk of `tests/transitions.rs` delivers every end of an action that
leaves the record waiting for another of its own only inside a close; a
second walk, from the owner's counted answer with no message, delivers every
end at the last second ahead of the request's deadline and at it, so the
counted attempts run out. The package itself is built at `opt-level = 2` in
the dev profile for the two walks' run.

**Reason:** an attempt that the engine retries behind a lost acknowledgement
can apply twice over an applier that does not look, and the record cannot
name an owner for an attempt it did not open. A read behind every uncertain
end, and a fence ahead of any further application or reply where a run can
still write, keep one
effective change and a reply that stays true of the target, with the waits,
the counts and the entries in the workflow's record and Temporal's
activities alone. A heartbeat each second with a timeout of 3 seconds lets a
stopped or killed worker's attempt end in seconds, where the start-to-close
bound alone takes a minute.

**What would change it:** a need to apply again behind an application of
unknown end under the same holder, which asks a fence version for that
holder, a cause the contract does not hold; a target whose verifier cannot
state the change's presence, which leaves every uncertain end `unread`; or
measured stalls of a worker longer than its heartbeat timeout tolerates.

## 2026-12-21: Replay is held between a head and the commit it stands on

**Decision:** from this entry's landing, `./check.sh` builds the commit the
head stands on, `HEAD^1`, or the commit that `FACTORY_RUNTIME_REPLAY_BASE`
names, beside the head, and runs one case that carries an update across the
two builds both ways: each build's worker carries to its result an update that
the other build's worker started, with its history replayed, and the four
histories of the case read equal as lists (`docs/VERIFICATION.md`, "Replay
across two builds"). This takes the place of issue 13's line "Within M2 a
history is replayable by the build that wrote it and by no other", under which
issues 22 and 28 to 31 landed. A change that the case refuses, a change of the
kind, the name or the order of the commands that its schedule reaches, also
behind the SDK's `patched`, comes to the maintainer until a pull request can
declare a break of replay.

**Reason:** the requirement asks for replay across an upgrade and a rollback,
and at a landing the head's pair is the base branch and the combined commit:
the upgrade one way and the rollback the other. The case reads "replayed"
from the history, its first task behind the stop on the workflow's own queue
and no failed task, and not from a passing result. The price: a second build
in the command's cache, about 2 GB, and its first build's time.

**What would change it:** a release, whose upgrade and rollback instructions
name the builds to hold; or a unit that must change the commands of an open
update ahead of the first release, which brings the declared break forward.

## 2026-12-21: The two transitions stand as a second statement, checked at every step of the walk

**Decision:** the duty contract's two high-risk transitions stand as one model
in Rust test code beside the walk, written from the contract's table, its D2,
D4, D5 and D6 and its catalog, and checked at every step the walk delivers,
with counts (`docs/VERIFICATION.md`, "The two transitions"). Four readings of
the ticket's statements hold, each where its words would refuse a step that the
correct record takes, and each reported to the lead, who kept the first two as
the maintainer's ruling on the statements:

- Statement 1, "each instruction ... a step adds is under the record's version
  and of a kind its state lets start": an instruction is a laying's end, and
  the laying started while its version was held. A laying that stands in the
  task that took the next version, counted an answer or fixed the result is
  listed under its own version, as the contract's task order lists it.
- Statement 2, "only over an action open or of unknown end with no passed read
  behind it": a passed read is one that found the change present. A close over
  an application that a read found absent behind a later version's install,
  with a refused application behind it, stays admitted.
- Statement 4, "no result is fixed with no install started": a result fixed
  with no close leaves no application that may still write; a failed
  assignment with an open install is fixed with no close, as D4 and D5 say.
- Statement 5, "a step adds no instruction": no instruction under the version
  that waits for its install, as T2 says ("no instruction is laid until it has
  returned"); a former version's laying that stands is listed as statement 1
  reads it.

**Reason:** the walk's rules judge the records a walk reaches and were written
by each unit's author beside the functions; the table's "what may start" speaks
of every state, and a second reading of it from the requirement is what the
requirement asks. More rules inside the walk were weighed and set aside: they
would share the authors' reading and count nothing. A model in a language of
its own was set aside as well: no property here needs fairness or an unbounded
count, and a Rust module reads the read-outs the walk makes.

**What would change it:** the contract's ruling on a reading above; a correct
step that a statement refuses, which comes to the maintainer ahead of a change
of the statement; or a property that needs fairness or an unbounded count.

