## 2026-12-22: The allocation's record carries the leads and the moves, and evaluates the rule once a task

**Decision:** `src/allocation/record.rs` keeps, beside the limits and the summaries, the leads on
record, the counter of the leads' numbers, the unsettled moves and, for each key, what the rule's
last evaluation leaves to keep (the spare moment, the `leads_at_most` it used and the marks of a
lowered bound) with the leaving leads, `waiting` and the end of the spare span that stands.
`task(record, events, at)` applies the task's changes and tells, reads the record once, applies its
answers and ends, reads it again, and then evaluates the rule once for each key
that has limits, an open duty, a lead or a kept evaluation, every key from the record as the
events left it, and takes the rulings: each transfer an unsettled move, the ask that many leads
under the next numbers, each retirement. The events gain a lead's answer (a number and a name), a
laying's end and a move's end (taken, refused or unknown); none fails a task, and one that names
nothing the record waits for changes nothing.

A lead the factory named enters when a summary first names it as a holder of its key, with the
moment of that task, and stands while an open duty of its key names it or an unsettled move of its
key names it as the target. An asked lead keeps the directory of `instructions` that stood at its
ask; its answer counts where it is `asked`, the name passes the rule of a transfer's target and no
other lead on record serves under it, and any other answer of a lead on record is kept as its one
latest refused answer, with no moment, so repeats leave the record equal. A retired lead leaves the
record when the laying of its retire instruction ends; a laying's end of either kind takes it out
of what is open, standing or spent, and a spent ask stays `asked`. A move settles where the record
reads its duty above the version the move expects either `held` or naming another holder than the
target, or drops the duty; its ends settle nothing, and an unknown end names it open again.

`open(record)` names the one timer (the earlier of the end of the earliest spare span later than
the task that kept it and the earliest `closes_by`), each owed laying (`leads/<k>/ask.md` and
`leads/<k>/retire.md` under the lead's directory) and each unsettled move whose end is unread or
unknown, of a key that has limits. The spare moment follows the rule's ruling of spare at the task:
none behind a task without spare or behind the key's last retirement, the task's own behind an ask
or a retirement, and else the one that stood. The read-out adds to `actual` each key's leads by
state and `waiting` where the key has limits, and the fields `leads`, `instructions`, `answers` and
`open`; `repairs` and a summary's `cause` stay reserved. The record encodes whole by serde as the
one value a turn carries, its limits as their file's path and text, and reads back equal.

**Reason:** D2 to D8 of the specification of scaling and its corrections 13 and 17 to 28, as issue
#105 carries them: the rule stays a pure function of a key's inputs and the record is the one place
that numbers, keeps and settles; reading a move's settlement from the summaries makes it hold in
whatever order the move's end and the duty's tell arrive; and a refused answer kept with no moment
keeps the record from growing with repeated answers (G2).

**What would change it:** the driver of the stack's moves (U7), where it needs an open item the
record does not name; a carried form across builds, which the first release states; or a later
correction of D4 to D6.
