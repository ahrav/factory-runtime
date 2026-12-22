## 2026-12-22: A laying and a reply heartbeat, so a killed worker holds neither for its 60 seconds

**Decision:** the laying of an instruction and the reply heartbeat each second,
from ahead of the look-ups of the request's paths until their write ends, and
run under the heartbeat timeout of 3 seconds that an
install and a read have. Their start-to-close timeout of 60 seconds, their
retries and the bound of each stand. The resolution of an address keeps its 5
seconds an attempt and takes no heartbeat. This adds to the entry "An update
rides out refused writes: two kinds of activity, one rule each, and an end of
`request`" (`71-refused-writes.md`), whose rule for the runtime's own writes
stays as written on every other point.

**Reason:** a worker killed with one of the two in its hands left the attempt
started for its 60 seconds beside workers that served (issue 183). An update's
end waited that long over a result that stood, and `request` could end at
status 3 over a result that read `completed`; the owner's laying was held to
the duty's deadline, so the owner was never asked; the successor's was held to
the request's, so the update failed at `assignment`. A shorter start-to-close
timeout with no heartbeat would see the death as soon, and would also end,
over and over, a write that waits on a slow sync under a worker that lives. A
second attempt settles an equal laying and an equal reply that stand. The price
is a heartbeat at the start of each laying and each reply, and two limits. A
worker stopped, or cut from the engine, for longer than 3 seconds over such a
write can go on with it beside the next attempt, and behind the update's end at
a path that a later request holds by then: the README's limits of the hold name
what that leaves, which took a pause of over 60 seconds before. And a worker of
an earlier build sends no heartbeat, so behind a rollback, or beside this build,
a laying or a reply that this build scheduled ends there at 3 seconds where it
takes longer, and is tried again until a worker of this build takes it.

**What would change it:** a pause of the engine that outlasts the heartbeat
timeout as a common case, where the next attempt does not ride it out; a cost
of the heartbeats that a comparison of the workload shows; or a resolution
that does more than read what the worker holds, whose lost attempt would then
be worth seeing ahead of its 5 seconds.
