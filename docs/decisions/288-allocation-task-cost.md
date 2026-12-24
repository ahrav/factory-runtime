## 2026-12-24: A task of the allocation evaluates the keys that it reaches

**Decision:** a task evaluates the rule at most once for each key, and only for a key that its
events, its reading of the record or its time reached since the key's last evaluation. The record
behind it is the one that an evaluation of every key leaves. So "evaluates the rule once for each
key" of `docs/decisions/105-leads-and-moves.md` reads: at most once for each key, and with the
outputs of an evaluation of every key. D2 of the specification of scaling, "the rule is evaluated
once a task", reads the same way.

A key is marked to be evaluated again where

1. an event, a reading of the record or a taken ruling changes its duties, leads or moves as the
   rule reads them. Three changes of a member set no mark, since the rule reads none of them: a
   refused answer kept on a lead, the kept end of a move, and an ask's laying that stands or is
   spent;
2. a taking changes what the record keeps of it;
3. the count of a name over every key's open duties and unsettled moves passes between 0 and 1, and
   an asked lead of the key serves under that name: D6's gate, the one place where the rule reads
   the other keys' names, lets a lead go only at 0;
4. the task's time reaches the kept end of its spare span, the one moment that the rule reads that
   time against.

A taken change of the limits, a record read back from its carried form and a task earlier than the
last one mark every key. Whether the pinned engine hands a task such a time was not read; where it
does, that task evaluates every key.

**The argument for a key that a task does not evaluate.** Its last taking changed nothing of the
record, and nothing that the rule reads for it changed since: its limits, leads, duties and moves,
what the record kept of it, the names of its asked leads that other keys hold, and on which side of
its span's end the task's time stands. So the rule rules the same, and the taking changes nothing
again. The taking itself reads the leads' counter and the task's time where it asks, retires or
starts a span, which changes the record and marks the key, and where it keeps a span's end, which
is mark 4. The argument stands in full beside `evaluate`.

Two of the marks are redundant by an argument and are kept. Mark 2: from what it just kept, the
rule rules the same. Every key of a record read back: the making of the view marks each key that
holds a member, and every other key is at rest. They cost little, and without them the argument
above would rest on two more properties of the rule. Two more choices are of that kind and are kept,
though neither is proved redundant and no history of the probe of planted defects gives another
record without one of them: the mark where the first holder of a name comes, the edge from 0 to 1
of mark 3, since a lead that the rule lets go under a name that nobody holds retires at that ruling,
so a key left unruled has no lead on its way out whose name can gain a first holder; and the order
of the takings, each behind the last key's ruling, since a taking changes for another key's ruling
only the names that its new moves hold, and each of those was held ahead of it or is the name of an
asked lead, which no asked lead of another key bears.

Where every key is marked, a key at rest is passed over still. A key is at rest where it has limits,
no open duty and no lead, and the record keeps of it exactly what the rule's evaluation of such a
key leaves: the `leads_at_most` it used, nothing waiting and nothing else. For such a key the rule
returns no transfer, no ask and no retirement, and it reads neither the task's time nor another
key's names.

The record keeps its members by key beside them, in a view: each key's open duties, leads and
unsettled moves with the names they hold, every name's count over all keys, the duties by
`closes_by`, each asked lead by its number and each duty's moves. Each change of a duty, a lead or
a move changes its own entries, and the reading of the record, behind a task's events, walks what
changed since it was last read. The evaluation behind it reads the members of the marked keys.
Of the names that the other keys' open duties and unsettled moves hold, the rule is handed those
that an asked lead of the key serves under. It looks for no other: D6's gate is the one place where
it reads them.

The view's entries by key are a function of the record's members, and the walk holds them against
those of a view made anew. Which keys are marked, whether every key is, and the time of the last
evaluation come from the events, the takings and the tasks' times, so the walk takes those three
from the record under test, and the whole task alone holds them. No carried form holds the view:
the leads and the moves
are carried as the same lists in the same order, a member that the form does not hold is refused as
before, and a record read back makes the view at its next task. The record's equality is written by
hand over the members that the carried form holds.

The whole task, which evaluates every key and hands the rule every name, stands in the record's
test module, and a walk of tasks holds `task` to it record for record, and the kept view to one
made anew. `settle`, `reckon`, `evaluate`, `Record::rule` and `take` stand there as they were ahead
of this change, under names of their own, over the members alone. A later change of what one of
those five functions does changes the walk's copy of it in the same commit; each event's own step
is shared, and the stated cases of `tests/allocation.rs` hold it. A later input of the rule takes a
mark or a wake in the view and a floor of the walk, which fails where the walk does not meet that
input, in the same commit.

This reads with the landed entries of issues #105, #106 and #122 and changes none of them: the
order of a task's events, the turn's carried form and the worker that keeps no run stay as they
are.

**Reason:** the worker keeps no run between two tasks (issue #122), so each task and each read
replays every earlier task of the history. Each of those evaluated every limited key, and for each
key read every open duty and every move of the namespace, so a replay cost its tasks times its
keys times its duties. An allocation of many keys was served late or not at all far ahead of its
first turn (issue #197).

**What would change it:** a further input of the rule, as a second moment that it reads the task's
time against or a second place where it reads the other keys' names, which takes its mark or wake
as above; or an output for a key with limits, no duty and no lead that depends on the task's time
or on another key.
