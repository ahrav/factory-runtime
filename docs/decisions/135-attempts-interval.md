## 2026-12-21: The record names the wait between two attempts of one kind on the target

**Decision:** behind an install, an application or a read of the verifier that ended `failed` by
the runner's report, the record opens the next entry of that kind at a due moment, 1 second
behind the first such end of the kind under the authority version (a read's counted behind the
latest application) and 2 seconds behind the second, working values. It names that moment as a
timer beside its deadlines (`attempt` in the read-out's `open`), which the driver starts as it
starts every timer the record names. An end of `unknown` opens the next entry at once, and so
does the read behind a failed application; the next application waits from that application's
end. No action is open during the wait; a transfer, the handoff, a close or a fixed result drops
it, a task reads both deadlines ahead of it, and the close's install and read take none. A
record that waits keeps timers alone, so its work state reads `blocked`, the word that the entry
"A factory's limits stand in one plain file, and an open duty has one of four work states"
gives timers alone, until the wait's timer opens the attempt, which reads `active`. A spent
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

## 2026-12-22: A statement of absent stands on the verifier's read of the side an applier writes

**Decision:** a verifier states the change absent only on a read that would show a change which
an applier of this request handed to the target; over a side of the target that can lag behind
an applier's write, a read that does not show the line states no finding and ends above status
0, and passes once it shows the line. An applier's own look for its line, where it makes one, is
a look at the side it writes to. The runtime's course stays as the entry above leaves it: it
takes `absent` as true and bounds no lateness, `unread` licenses no second request under a new
id, and the read behind a new version's install stands on the same condition. A read with no
finding fails, so the wait above stands between such reads, and the update fails at
`verification` with `unread` once its reads are spent. The contract's parts 3, 4 and 5 and both
instructions say so; `version` stays 0.

**Reason:** over a target that takes a write at once and serves reads from a copy, a read stated
the change absent inside a tenth of a second behind a completed application, and the result read
`absent` over a target that held the line a second later; behind an application that handed the
line over and then failed, that read started a second application, and the target held the line
twice (issue 139). The wait between attempts moves that bound and does not close it: at a
lateness of 2.5 seconds the line was written twice behind a result that read `completed`. The
runtime cannot see a target's lateness, and any figure of its own, a second read behind the wait
or a longer wait, would be a guess about every adopter's target. The verifier is the adopter's
program and knows which side of its target it reads, so the condition is its own.

**What would change it:** an adopter whose target can give no read of the side it writes to and
can state a bound on its lateness: that would bring forward a second read behind the wait, or a
lateness that the request states and the runtime waits out ahead of a read that counts.

## 2026-12-22: A record that waits for its next attempt reads in by its due moment and stands at no safe pause

**Decision:** the read-in of a record (the entry "A checkpoint is a directory read with no
engine, and its digest is SHA-256 by `aws-lc-rs`") holds a retry to the wait: an install, an
application or a read behind a failed one of its kind that its version counts stands in the
first task at or behind its due moment, 1 second behind the first such end and 2 seconds behind
the second, so that no entry of a later millisecond than the due moment's stands ahead of its
start; behind any other end an entry stands at that end, as before. A stage that runs keeps an
entry open or waits for its next attempt, by the writer's own test. The attempt's timer is no
deadline's: `record::safe_pause` refuses a record that keeps it open, with the timer named, so
`export` and `next` refuse a record between two attempts as they refuse one whose action runs,
and the list of the states at a safe pause stays the one of the entry "A checkpoint is written
by a command of its own, at a safe pause, from two reads, durable ahead of its rename". The due
moment of the attempt's timer reads in to the millisecond, as each moment does.

**Reason:** the read-in holds the entries to the writer's rules, and the writer no longer opens
a retry in the task that read a failed end; a reader that kept the earlier rule would refuse
every record that holds a retry. The safe pause: behind the wait the next action is an install,
an application or a read on the target, for which `next` has no line, and ahead of the wait
those instants stood inside one task, where no export fell; refusing them keeps what a
checkpoint can hold as it was, at the price of a refusal for a second or two, which the
caller's second call answers. Weighed and set aside: the wait as a safe pause by the letter of
the predicate, timers alone, which adds states that `next` would have to refuse or to name by
new lines, and a set whose next action is an attempt on the target.

**What would change it:** a line of `next` for an install's, an application's or a read's next
attempt, or waits long enough that an operator cannot find a pause between them.
