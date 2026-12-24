## 2026-12-24: A task of the allocation evaluates no key at rest

**Decision:** a task evaluates the rule for each key that has limits, an open duty, a lead or a
kept evaluation, but for a key at rest. A key is at rest where it has limits, no open duty and no
lead, and the record keeps of it exactly what the rule's evaluation of such a key leaves: the
`leads_at_most` it used, nothing waiting and nothing else. So "evaluates the rule once for each
key" of `docs/decisions/105-leads-and-moves.md` reads: at most once for each key, and with the
outputs of an evaluation of every key. D2 of the specification of scaling, "the rule is evaluated
once a task", reads the same way.

For a key at rest the rule returns no transfer, no ask and no retirement, and it reads neither the
task's time nor another key's names. Evaluating the key again therefore leaves the record as it
stands, at any later task, until an event gives the key a duty or a lead or changes its limits.

The record keeps its members by key beside them, in a view: each key's open duties, leads and
unsettled moves with the names they hold, every name's count over all keys, the duties by
`closes_by`, each asked lead by its number and each duty's moves. Each change of a duty, a lead or
a move changes its own entries, and the reading of the record, behind a task's events, walks what
changed since it was last read. The evaluation behind it still reads the members of every key that
is not at rest.
Of the names that the other keys' open duties and unsettled moves hold, the rule is handed those
that an asked lead of the key serves under. It looks for no other: D6's gate is the one place where
it reads them.

The view is a function of the record's members. No carried form holds it: the leads and the moves
are carried as the same lists in the same order, a member that the form does not hold is refused as
before, and a record read back makes the view at its next task. The record's equality is written by
hand over the members that the carried form holds.

The whole task, which evaluates every key and hands the rule every name, stands in the record's
test module, and a walk of tasks holds `task` to it record for record, and the kept view to one
made anew. `settle`, `reckon`, `evaluate`, `Record::rule` and `take` stand there as they were ahead
of this change, under names of their own, over the members alone. A later change of what one of
those five functions does changes the walk's copy of it in the same commit; each event's own step
is shared, and the stated cases of `tests/allocation.rs` hold it.

This reads with the landed entries of issues #105, #106 and #122 and changes none of them: the
order of a task's events, the turn's carried form and the worker that keeps no run stay as they
are.

**Reason:** the worker keeps no run between two tasks (issue #122), so each task and each read
replays every earlier task of the history. Each of those evaluated every limited key, and for each
key read every open duty and every move of the namespace, so a replay cost its tasks times its
keys times its duties. An allocation of many keys was served late or not at all far ahead of its
first turn (issue #197).

**What would change it:** an output of the rule for a key with limits, no duty and no lead that
depends on the task's time or on another key; or a second place where the rule reads the other
keys' names.
