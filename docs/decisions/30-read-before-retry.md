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
the reason where no report came (its bound passed, the runner stopped it
there, its heartbeat missed, it never started, or the duty moved
or ended while it was open); a later end counts for nothing. This changes the entry
"A command is stopped at its attempt's timeout" on one point: the
application no longer keeps one attempt, and an install, an application or a
read that the worker stops at its 60 seconds ends `unknown`. An activity
syncs the evidence it names and its directories ahead of its end, as the
entry on the syncs states. Laying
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
application, over an action that is open, or over an install, an application or
a read of unknown end with no read behind it that found the change, it is
`closing` (E2): the record takes the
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
