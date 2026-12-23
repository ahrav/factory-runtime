## 2026-12-22: The allocation runs on a task queue of its own, and its two commands name the cause of no outcome

**Decision:** this entry takes the place of two clauses of "The allocation
runs as one workflow a namespace, changed by `allocate` and read out by
`allocation`": the one that registers the allocation "on the duties' worker
and task queue", and the one that ends `allocate` at 3 with one line for
every course with no outcome. The rest of that entry stands. It repairs
issue 192.

The allocation runs on `ALLOCATION_QUEUE`, a task queue of its own. The
process `worker` runs the duties' queue in its rooms, 4 workers of the engine,
and one more worker of the engine on the allocation's queue, on the first
room's connection; one TERM, INT or HUP stops them all, and the process ends
once each has. The allocation's worker keeps the library's own slots where a
room takes one task at a time: it serves one run, so no other run's task waits
in its hands, and with one slot a change's task waited on the server behind the
run's reads, more of which then showed the change at the earlier task's moment.
A failure of the allocation's worker alone
stops no duty: the process serves its duties on, says so on its standard
error once that worker's run has returned, and a worker started anew serves
the allocation again. Where the duties' run fails, as at a query of a workflow
the worker does not hold or at its first question to the server, the process
stops the allocation's worker too and, once that has drained, ends at status 1
with one line. It awaits no end of the library's own behind a failed run,
which never comes: a worker that did said nothing and outlived its TERM. A
panic inside the library that escapes one worker's run drops the other without
its drain: the process ends as a killed worker does, and leaves what the
contract states of one. A worker of a build that holds no
allocation polls the duties' queue alone, so it takes no task of the
allocation; with such workers alone `allocate` ends at 3, `allocation` at 1
with the line that no worker gave the allocation, and the duties go on. No
file the runtime lays and no line it prints holds the queue's name.

Both commands ask the server for the namespace ahead of their own call. Where
it holds none of that name they end at 1 with a line that names the variable
and not the namespace, and nothing was sent. Where that question fails
otherwise, neither makes a further call, which could read one not held as
version 0: `allocate` ends at 3 with the cause, and `allocation` at 1.
`allocate` says `no outcome in
15s` where the 15 seconds were spent, and otherwise that the change has no
outcome with its cause: the failed connection's, the failed call's by the
description of the server's code, or that the engine gave no read-out that
shows the change's end. A failed call's line leaves the server's message out,
since it can name the run.

An allocation that a build of `main` started on the duties' queue ahead of
this entry stays on that queue, since the engine moves no standing run. The
duties' worker of this build holds the allocation's workflow as well, so the
run is served where it stands: both commands work on it as on any other. It
is the one case in which a task or a read of the allocation takes one of the
duties' rooms, and it stays a hazard for a worker of a build that holds no
allocation, as before: a read that reaches such a worker stops it for good.
Without that registration a read stopped a worker of this build in the same
way. The steward moves the allocation to its own queue by ending that run:
the steward first stops each caller of the two commands, an earlier build's
among them, and lets its calls and retries end, discards each `allocate` that
ended at 3 and waits to be sent again, since its version can match one of the
new allocation, and deletes the run by the engine's own act
`DeleteWorkflowExecution` on the id `factory-runtime.allocation`, as
`temporal workflow delete` calls it, which loses its record. `allocation` then
says that none stands, and `allocate --expect 0` of this build or a later one
starts it anew at version 1, on its own queue. An earlier build's first change
starts it on the duties' queue wherever no run stands: ahead of that last step,
in a namespace where no allocation ever stood, whose callers stop first as
well, and behind a rollback, so a later move forward needs the deletion again.
Once a run stands on its own queue, an earlier client's change reaches it by
its id and moves no queue. A termination alone does not
do: the engine keeps the closed run, and each change is refused as to an
ended allocation. No release holds the two commands, so no released build
started such a run.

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
workflow and serves on; a cost of the second queue's polls that a budget does
not hold; or, for the registration on the duties' worker, no namespace left
whose allocation stands on the duties' queue.
