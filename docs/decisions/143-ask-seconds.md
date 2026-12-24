## 2026-12-24: An ask that no answer meets in `ask_seconds` lapses, and its lead retires in that task

**Decision:** each entry of a limits' file carries `ask_seconds`, required and with no default: whole
seconds from 1 to 3,153,600,000, the 100 years that bound a request's deadline and `spare_seconds`.
At a task that many seconds or more behind the end of an ask's laying, by the limits that stand, a
lead with no counted answer is leaving. Its room is credited no more, it is no candidate of spare,
and since it has no name the gate passes and the same ruling retires it. The budget of that ruling
still counts it: while demand remains that no asked lead covers, a further lead is asked for there
where `leads_at_most` leaves another place, and else at the next evaluation, whatever brings it. A task reads its answers ahead
of the rule, so an answer that it reads counts. A later one is refused and changes nothing but that
lead's latest refused answer, and nothing once the lead is off the record.

**The time counts from the end of the laying.** The moment is that of the task that reads the ask's
file laid. An ask whose laying is refused, or ended with its attempts spent, has none: it does not
lapse, retires nobody and frees no place, and a laying that fails and then succeeds starts the time at
its success. A lead that was never told cannot be late, and asks that a directory refuses stay inside
`leads_at_most`, as ahead of the lapse; counted from the ask, each lapse there added a retired lead
and a laying that never ends. The bound is on that growth alone: a retired lead whose `retire.md` is
refused stands outside it. A bound on what a lapse leaves behind, held some other way, would change it.

A lead whose ask's laying ended with its attempts spent reads `asked` and keeps its place and its room
for waiting duties until its answer counts, spare or a lowered `leads_at_most` retires it, or its key's
entry goes. Neither `instructions` nor `open` of the read-out names such an ask, and the read-out gives
no reason: the worker's line and the failed activity in the run's history do.

The record gains no field: its lead's entry already keeps the end of the ask's laying, absent while
none has ended with the file laid, and the rule now reads it. The one timer is due at the earliest
lapse as well, beside the earliest end of a
spare span and the earliest `closes_by`. The carried form stays at version 0, since its own members
are as they were; the limits' text inside it is the one that this build's reader takes.

With an adapter that answers no ask, each lapse brings the next ask for as long as such demand remains,
a new number and two files each time where both layings end well.

**Across builds:** a declared break. A build with the field refuses an entry without it, and an earlier
one an entry with it, while a change with no entry reads under both; no path is kept for the earlier
form. A read-out at a lower version than the one last seen is a sign of it, as a failed task is;
`docs/UPGRADING.md` says what a factory does. No release holds an allocation. Between the ticket's two
units a carried record reads as written, and a history's timers do not replay, the time counting from
the asking in the first; no build of `main` wrote such a history, since the two land together.

**Which keys a task evaluates:** two sentences of `docs/decisions/288-allocation-task-cost.md` read
otherwise from this change on, since the rule now reads the end of an ask's laying and the task's time
against its lapse. Its first mark names an ask's laying that stands among the changes that the rule
does not read: the rule reads it, and it marks its key, as each change of a lead does; a spent laying
sets no mark still. Its fourth names the end of the spare span as the one moment that the rule reads
the task's time against: there are two, that end and the lapse of an ask that stands with no counted
answer, and the first task that reaches either rules the key. Its argument for a key that a task does
not evaluate reads so: a key at rest is passed over still, and of any other the last taking changed
nothing of the record, and nothing that the rule reads for it changed since, its standing asks'
layings among its leads, nor on which side of its span's end and of its asks' lapses the task's time
stands. A lapse already due at the key's last evaluation retired its lead there and needs no wake.
Each taking keeps the key's earliest lapse by the limits that stand, and a taken change of them marks
every key.

**Reason:** point 29 of the comments of issue #73, with point 31 on a lead that leaves already. An ask
that nobody answered kept one of `leads_at_most` and the credit of `held_at_most` places for as long
as the duties it was asked for waited. In an outside reader's model of "5 times demand" with one of
four asks unanswered, duties waited 327 duty-seconds in all, against 156 with 60 seconds for an ask.
The upper bound is a working value: with the engine's own times it keeps an ask's sum in range, and the
sum is checked, so an ask laid near the greatest moment lapses at no task.

**What would change it:** a bound on repeated lapses with no answer between them, which waits for a
run of the built rule; or a release that promises an allocation's history across builds.
