## 2026-12-22: A duty tells the allocation where its request says so, and the allocation's history turns with its record whole

**Decision:** a request may carry `"tell": "allocation"`. Its duty then sends its summary
(`Record::summary`) as a signal, `tell`, to the allocation's id with no run id, in each workflow
task that changes the summary, the last in the task that fixes the result. The run loop sends it,
once a task, behind the task's messages and its own step, against the summary last told, which the
workflow keeps with the count of its tells beside the record; so what a handler changed is told as
well, and a task tells once. The signal's future is dropped: with no allocation, or where the
engine refuses the signal, the duty's history holds the failed signal and one task that its outcome
brings, and nothing else follows.
The signal takes a token of its own, so a cancel request drops no later tell. A request without
the field sends no command it did not send before.

A telling duty's move is weighed with its tells in the count of moves that the landed entry
`docs/decisions/185-room-for-the-reply.md` states: three a move, each its summary, 1,024 bytes and
five events, and half as many for each input of the reserve. Such a duty is refused a move sooner,
with room for its reply. Without the weight the engine ended it with no reply behind fewer moves
than the count allowed, which breaks the promise that a telling duty ends as the same request
without the field does.

The allocation's workflow takes a tell as it takes a change: one JSON payload that reads as a
summary, with no member that a summary does not hold, goes to the record's `task`, and any other
changes nothing. It checks no field of a
summary against another, since a duty's own workflow is the one sender in the runtime; the server
takes no signal whose input holds more than 2 MiB.
The reader of the carried form checks that form's `version` and its members, the limits by the
limits' reader, and none of the record's own rules (an asked lead's instruction directory, a
move's source, a key or a lead's number that stands twice), since the record a run reads is the
one the run ahead of it wrote, and another needs a party that writes the engine's history.

The allocation's history turns, by the engine's own continue-as-new, at a task that brings a
change or a tell and at which the engine suggests a new history: at 4,096 events or 4 MiB by the
pinned server's figures. The runtime adds no threshold of its own. The new run's one input is the
record in its carried form, the record's own encoding under a `version` of that form, 0, held by
the file `tests/allocation/carried-v0.json`. A change of that form takes its next `version`, so a
build of another form refuses the record by its version, and a member that a build's form does not
hold is refused as well. The engine refuses a turn while a signal waits that
the task did not read; the task fails, and the next one reads that signal as well and turns. A
carried record that does not read, as of a later version, fails the task and leaves the run open
with its input; it is read in the run and not at the workflow's construction, where a panic ends
the worker. A record above 2,000,000 bytes in the carried form does not turn, since the server
ends a run whose turn carries more than 2 MiB.

Two bounds stand on a run between two turns. The server refuses a run's 10,001st signal, so a run
meets that where 10,000 signals arrive with no task of the allocation completed between them, and
the next completed task reads them all and turns; where its record is too large to turn, and
then no task makes room; or where a build with no turn filled it, and then no signal brings a
task. A tell fails in its duty's history. `allocate` reads ahead of its change, so with no task
completed it ends at 3 at its read and sends nothing; it ends at 1 with a line of its own only
where a worker answers that read at the expected version on a run that holds 10,000 signals, as
in the last two cases. The server ends a history at 51,200 events or 50 MiB, which a run whose tasks
complete and turn does not near; one with no task completed, or whose record is too large to turn,
goes on toward them, and its record is lost where it reaches one.

The turn stands under a patch whose name ends with the history's length at its task. A build with
no turn may have driven a run past the suggestion; its tasks replay with no marker and so with no
turn, and the task in progress, which asks a name that no earlier task asked, turns.

The turn names the allocation's own task queue. A run that a build of `main` started on the duties'
queue, which the duties' worker of this build serves where it stands, so moves to its own queue at
its next turn, with its record whole, and not at once. The deletion by which the entry on that
queue has the steward move such a run stands for a move ahead of the turn, and for a run that
cannot turn.

A query refused for a run that continued as new reads as no read-out and not as an ended
allocation: the server resolves the id to its current run ahead of its look at that run's status,
and a turn can come between the two.

**A break of replay across builds:** the rollback over a run that a turn carried. A build without
the turn that serves the allocation's queue fails that run's tasks at the creation of the workflow,
and an earlier one takes none of them; either way its duties go on, and `allocate` and
`allocation` give no value until a build with the turn serves the run again, with nothing lost
inside the server's bounds above. Such a build also refuses a request that carries the field: its
worker fails such an update for good where it takes the first task, can fail it where it takes an
activity, and fails any later task until a build that knows the field serves it. So a request
carries the field once no worker of an earlier build polls, and a rollback waits for the end of
each duty that tells. A request without the field replays both ways.

**Reason:** D1 and D2 of the specification of scaling (issue #73) and points 24 and 25 of its
comments. The gate is the field alone: the field stands in the workflow's input and replays the
same, a patch marker writes a marker into a new history, and a worker option is recorded in no
history and can differ between the worker that wrote a history and the one that replays it. The
turn lands with the tells, since the allocation is one run for a namespace's life and each tell is
one of its signals. One patch name for every turn would never turn a run taken over, since the
library keeps a patch's first answer, a replayed task's, for the rest of the task; no patch would
replay a turn at the earlier build's own tasks and lose what they read behind it. A stack case
holds each.

**What would change it:** a record near the carried form's bound in use, which asks for a turn
that weighs the run's bytes against the record's; a party other than a duty's own workflow that
may send a tell, which asks for a check where the tell is read; a change of the record's fields,
which takes the carried form's next version; or a build that no longer meets a run written ahead
of this one, which may drop the patch.
