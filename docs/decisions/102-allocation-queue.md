## 2026-12-22: The allocation runs on a task queue of its own, and its two commands name the cause of no outcome

**Decision:** this entry takes the place of two clauses of "The allocation
runs as one workflow a namespace, changed by `allocate` and read out by
`allocation`": the one that registers the allocation "on the duties' worker
and task queue", and the one that ends `allocate` at 3 with one line for
every course with no outcome. The rest of that entry stands. It repairs
issue 192.

The allocation runs on `ALLOCATION_QUEUE`, a task queue of its own. The
process `worker` runs one worker of the engine on the duties' queue and one
on the allocation's, on one connection; one TERM, INT or HUP stops both, and
the process ends once both have. A failure of the allocation's worker alone
stops no duty: the process serves its duties on, says so on its standard
error once the engine's library has ended that worker, and a worker started
anew serves the allocation again; the end of the duties' worker by itself
stops the allocation's. A worker whose first question to the server failed
can hang in the library's end: nothing is said of it then, and the process
does not end at its TERM, as on the base. A worker of a build that holds no
allocation polls the duties' queue alone, so it takes no task of the
allocation; with such workers alone `allocate` ends at 3, `allocation` at 1
with the line that no worker gave the allocation, and the duties go on. No
file the runtime lays and no line it prints holds the queue's name.

Both commands ask the server for the namespace ahead of their own call. Where
it holds none of that name they end at 1 with a line that names the variable
and not the namespace, and nothing was sent. `allocate` says `no outcome in
15s` where the 15 seconds were spent, and otherwise that the change has no
outcome with its cause: the failed connection's, the failed call's by the
description of the server's code, or that the engine gave no read-out that
shows the change's end. A failed call's line leaves the server's message out,
since it can name the run.

An allocation that a build of `main` started on the duties' queue ahead of
this entry has no path here. No worker of this build holds its workflow, and
a worker of this build still polls that queue. Read from runs on the stack:
with no worker `allocation` ends at 1 with the line of no worker and
`allocate --expect 1` at 3 with `no outcome in 15s`; with a worker of this
build a change ends at 3 with the same line, and a read behind it at 1 with
`the engine gave no read-out of the allocation`, with the duties at work; but
a read with no change ahead of it ends at 1 with that same line and stops the
worker for good, as it stops an earlier build's: it lays no further
instruction and does not end at its TERM. So the steward stops the callers
of both commands, discards each `allocate` that ended at 3 and waits to be
sent again, since its version can match one of the new allocation, and
deletes that run ahead of the first read, by the engine's own act
`DeleteWorkflowExecution` on the id `factory-runtime.allocation`, as
`temporal workflow delete` calls it. Behind the deletion `allocation` says
that no allocation stands, and the next `allocate --expect 0` starts the
allocation anew at version 1. A termination alone does not do: the engine
keeps the closed run, and each change is refused as to an ended allocation.
No release holds the two commands, so no released build started such a run.

This entry adds one row to the roadmap that "Where the roadmap stands" names,
for a build to come: a worker that meets a workflow it does not hold says so
on its standard error.

**Reason:** a read of the allocation that reached a worker of the release
v0.1.0, or of `main` ahead of the allocation, on the shared queue stopped that
worker for good, with nothing printed: the engine's library ends a worker's
polls at a query of a workflow the worker does not hold. A rolling move to
this build lost each earlier worker so, and a rollback with an allocation
standing stopped every duty of the namespace. The task queue is what the
engine routes by, so a queue of its own keeps the tasks from such a worker
with no change of that worker. One line for three courses sent a caller with
no server, or with a namespace the server does not hold, to a repeat that
settles nothing.

**What would change it:** a library that answers a query of an unknown
workflow and serves on; or a cost of the second queue's polls that a budget
does not hold.
