## 2026-12-24: An ask that no answer meets in `ask_seconds` lapses, and its lead retires in that task

**Decision:** each entry of a limits' file carries `ask_seconds`, required and with no default: whole
seconds from 1 to 3,153,600,000, the 100 years that bound a request's deadline and `spare_seconds`.
At a task that many seconds or more behind the task that ruled an ask, by the limits that stand, a
lead with no counted answer is leaving. Its room is credited no more, it is no candidate of spare,
and since it has no name the gate passes and the same ruling retires it. The budget of that ruling
still counts it: while demand remains that no asked lead covers, a further lead is asked for there
where `leads_at_most` leaves another place, and else at the next evaluation, whatever brings it. A task reads its answers ahead
of the rule, so an answer that it reads counts. A later one is refused and changes nothing but that
lead's latest refused answer, and nothing once the lead is off the record. An ask that could not be
laid lapses as any other.

The record gains no field: the moment that an asked lead entered it is the task of its ask, and the
rule now reads it. The one timer is due at the earliest lapse as well, beside the earliest end of a
spare span and the earliest `closes_by`. The carried form stays at version 0, since its own members
are as they were; the limits' text inside it is the one that this build's reader takes.

With an adapter that answers no ask, each lapse brings the next ask for as long as such demand remains,
a new number and two files each time where both layings end well.

**Across builds:** a declared break. A build with the field refuses an entry without it, and an earlier
one an entry with it, while a change with no entry reads under both; no path is kept for the earlier
form. A read-out at a lower version than the one last seen is a sign of it, as a failed task is;
`docs/UPGRADING.md` says what a factory does. No release holds an allocation.

**Reason:** point 29 of the comments of issue #73, with point 31 on a lead that leaves already. An ask
that nobody answered kept one of `leads_at_most` and the credit of `held_at_most` places for as long
as the duties it was asked for waited. In an outside reader's model of "5 times demand" with one of
four asks unanswered, duties waited 327 duty-seconds in all, against 156 with 60 seconds for an ask.
The upper bound is a working value: with the engine's own times it keeps an ask's sum in range, and the
sum is checked, so an ask that starts near the greatest moment lapses at no task.

**What would change it:** a bound on repeated lapses with no answer between them, which waits for a
run of the built rule; or a release that promises an allocation's history across builds.
