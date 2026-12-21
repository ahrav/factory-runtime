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
runs. The price: 659 changed production lines under `src/` and 513 test
lines, against the milestone's bound of 650 and 500.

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
stands for one activity with the engine's retries inside it. A query named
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
the duty is closed, `<name>` holds it or is no id of a request's form), which
leaves no event; its handler, a plain function with no wait, reads its own
task's deadlines, compares again and raises the version in the same step, or
refuses by value: `Record::transfer` owns that verdict for the handler and
for the walk. The command ends at 0, at 1 with the reason or where the server
holds no open update of that id, and at 3 where no outcome came: its call
timeout of 15 seconds passed, a working value, since a task can wait 10
seconds on the sticky queue of a killed worker, the SDK's default and no
lower bound on every call, or the call ended with another error. The
deadline's handoff is the same step with the cause `deadline`, made once by
the first task at or behind the duty's deadline that finds the assignment
open and another holder than the successor.

A task reads in this order: the request's deadline and a handoff that is due,
both by the task's time whether or not a timer's end stands in the task, then
its answers, its transfers, and last the ends of what the record keeps open.
`record::task` writes that order and `Record::reckon` the deadlines, and the
first task follows it as every other does. A timer wakes the workflow and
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
answer, and any other input, of any encoding, is an answer in nobody's name,
kept `refused` with its reason; no input fails a task. The `transfer` update
decodes an object of `to` and `expect`; an input it cannot decode is rejected
by the SDK ahead of the validator, leaves no event and fails no task.

An answer is judged by version, then by name (the parent's D3): it counts
while the assignment is open, in the holder's name, under the present
version, or with no version while that version is the first its name holds.
A transfer over an open application or verification names the holder and
leaves the stage as it is: no answer counts there, and no handoff is made.
An instruction is laid for the holder the record names, also a name the
request does not hold, with `- authority: <n>` and an answer line with
`--authority <n>`; a laying leaves a standing instruction of a higher version
and replaces one of a lower version, the layings of one name taking turns
under a lock of its directory.

The accepted cost (D3): an answer sent in time is refused where no worker ran
across the duty's deadline, since the first task behind it hands the duty on
ahead of the answer.

**Reason:** a compare and a raise in one step of one handler, with no wait
between them, let exactly one of two transfers that expect one version
through, and the handoff as that step leaves the record a reader can trust:
who holds the duty and under which version. A deadline read by the task's
time keeps an end in a late task from passing its stage, and the ends last
give one outcome for one set of events whatever tasks they fall into. The
price: 754 changed production lines under `src/` against the ticket's bound
of 450, and the walk of `tests/transitions.rs`, which now delivers transfers
and answers by version, runs some 23 seconds longer.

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
deadline. A refusal is recorded `refused`, as the engine's non-retryable
failure, and one under the present version fails its stage.

This changes the entry above, "A transfer is one update", on one point: a
transfer over an open application no longer leaves the stage as it is. The
application is left to run, its entry ends `unknown` and its later end
counts for nothing, and the stage goes back to the assignment of the new
holder, who answers under the new version. A transfer over an open
verification leaves the verification to run, since it changes nothing. The
duty's deadline is read once by the first task at or behind it over any open
stage, and hands the duty on only where that task finds the assignment open,
so an application that gives way to an assignment behind that deadline meets
no handoff.

Two departures stand until the next unit (U4), which reads the target behind
an entry of unknown end and owns the close. A verification that a transfer
finds open goes on under its own version while the duty is `moving`, a state
the parent's table of the transfer leaves out, and its end closes the duty as
before; D5 would end it `unknown` and ask a second answer and application for
a change already read. And a result that fails at the assignment behind a
transfer over an application names that stage and no `answered_by`, as the
result's format asks today, where D6 would name the application and the
holder whose answer counted last; the change can stand at the target behind
such a result. An install or a verification left open at a close keeps its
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
the reason where no report came (its bound passed, its heartbeat missed, it
never started, or the duty moved or ended while it was open); a later end
counts for nothing. An activity syncs the evidence it names ahead of its
end. Laying an instruction and replying are the workflow's own writes and
keep three engine attempts each.

Behind an application of `failed` or `unknown` end, the next action on the
target, once no install is due, is a read (E1): one that finds the change
present completes the update with no second application, one that finds it
absent alone lets a further application start, and one that finds neither
(another status, no evidence, no finding, no report) is read again while the
attempts allow. A read finds the change present where the verifier passed
and its evidence states `- found: present`, and absent where it failed and
its evidence states `- found: absent`. A refusal is judged ahead of that rule
and fails its stage at once. Where the duty ends, at the request's deadline
or by spent attempts, a refusal or a failed laying, with no read behind the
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

This ends the two departures that the entry above, "The target admits by
version", left to this unit. A verification that a transfer finds open ends
`unknown` and the target is read again under the new version once its
install returned, with no second answer, since the stage stays the
verification. A result behind a transfer over an application names the
application and `answered_by`. An install or a read left open at the duty's
end now ends `unknown` as well.

The walk of `tests/transitions.rs` delivers every end of an action that
leaves the record waiting for another of its own only inside a close; a
second walk, from the owner's counted answer with no message, delivers every
end at the last second ahead of the request's deadline and at it, so the
counted attempts run out. The package itself is built at `opt-level = 2` in
the dev profile for the two walks' run.

**Reason:** an attempt that the engine retries behind a lost acknowledgement
can apply twice over an applier that does not look, and the record cannot
name an owner for an attempt it did not open. A read behind every uncertain
end, and a fence ahead of the read where a run can still write, keep one
effective change and a reply that stays true of the target, with the waits,
the counts and the entries in the workflow's record and Temporal's
activities alone. A heartbeat each second with a timeout of 3 seconds lets a
stopped or killed worker's attempt end in seconds, where the start-to-close
bound alone takes a minute.

**What would change it:** an applier that can make its change twice under
one version with no look, read late, where only a fence ahead of every
further application would keep one change; a target whose verifier cannot
state the change's presence, which leaves every uncertain end `unread`; or
measured stalls of a worker longer than its heartbeat timeout tolerates.
