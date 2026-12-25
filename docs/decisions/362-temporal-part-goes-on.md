## 2026-12-25: The Temporal part goes on: its first task replaced the factory's pass of due decisions

**Decision:** the Temporal part of the runtime stays. Its first real task is the
decision that falls due on an incident of the factory. The runtime holds who
decides, the due time, the successor and the version under which each decides.
The factory's own pass at each tick of its program is deleted, with the notice
by which a former holder took a decision back. The factory keeps the record of
its incidents, the choice of the successor from its table of duties, and one
command that passes a decision by hand.

**Reason:** the trial that `docs/ADOPTION.md` states under "observation". Over
the six days before it, the factory's own pass came a median of 5.5 minutes
late, and on 2,089 of 7,012 passed decisions both sessions acted. In the live
form one of the two is refused.

**The price:** some 500 lines of shell join the factory with the runtime, and
about 90 lines of its program went, so this task alone made the factory's code
larger. What it bought is the refusal. The pass depends on one host, and the
sessions that a passed decision waits for are as few as before: the runtime
makes no session answer sooner.

**What would change it:** a week in which the runtime loses a decision or lets
two sessions decide one; or no second mechanism of the factory that it can
replace by the end of January 2027.
