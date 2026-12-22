## 2026-12-21: The record names the wait between two attempts of one kind on the target

**Decision:** behind an install, an application or a read of the verifier that ended `failed` by
the runner's report, the record opens the next entry of that kind at a due moment, 1 second
behind the first such end of the kind under the authority version (a read's counted behind the
latest application) and 2 seconds behind the second, working values. It names that moment as a
timer beside its deadlines (`attempt` in the read-out's `open`), which the driver starts as it
starts every timer the record names. An end of `unknown` opens the next entry at once, and so
does the read behind a failed application; the next application waits from that application's
end. No action is open during the wait; a transfer, the handoff, a close or a fixed result drops
it, a task reads both deadlines ahead of it, and the close's install and read take none. A spent
install stays `moving` until a transfer, the handoff or the request's deadline, and an answer
refused then says so. This changes the entry "The update counts its attempts, reads before it
retries or replies, and closes behind a fence" on one point: the next attempt behind a failed
one no longer opens in the task that read its end.

**Reason:** each attempt on the target is an entry of the record and one engine attempt, with a
read between two applications, so the engine's retry, whose interval the contract stated before
that entry, cannot come back without attempts the record does not name. With no time between
them three attempts stood inside 70 milliseconds, and a fault of a tenth of a second failed an
update that the engine's interval had ridden out for some 3 seconds (issue 135). A timer the
record names keeps every wait in the record, under the deadlines it reads first. The trade, a
floor: reads that all fail end their stage at least 3 seconds later, applications that all fail
up to 9 seconds later, since the reads behind each take their own waits, and a spent install is
spent 3 seconds later, the update still failing at the request's deadline.

**What would change it:** measured faults at a target that outlast the two values and that an
update should ride out, or deadlines that the 3 seconds make too short.
