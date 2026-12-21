## 2026-12-21: The worker keeps no run of a workflow between tasks

**Decision:** the worker sets the SDK's cache of workflow runs to 0
(`max_cached_workflows(0)`, where the SDK's default keeps 1,000), so it keeps
no run between tasks and polls no sticky queue of its own: each workflow task
replays the update's history whole, at the tasks' own times, and the worker
holds one run at a time, so the tasks and reads of its updates take turns.
This states, beside the entry "A transfer is one update, and one task reads in
one order", which stands as written, the case of a query's pass: a query that
the server hands to a worker while no task of the update is pending or
running, as issue 122's runs showed, reaches a history that can hold events
behind the last started task, and the worker hands those events to the
workflow's code in a pass of its own, at the time of the earlier task; a query
sent while a task is pending travels on that task and makes no pass of its
own. With a kept run the next task sent the commands of that pass; with none
the pass is thrown away and the task that reads the events replays them at
its own time, so each answer, timer's end and activity's end is judged in its
own task in that entry's order. No task waits on a sticky queue of a worker of
this build, so the 10 seconds on a killed worker's sticky queue that that
entry names stand only for a task that an older worker's queue already holds;
the 15 seconds of `transfer` and of `record` stay working values. A read that
a query gives while the update is open still comes from the query's own pass;
a read that travels on a workflow task is the next change of issue 122.

**Reason:** with a kept run, a read of the record under way behind a killed
worker let the owner's answer that the server took ahead of the duty's
deadline count in a task behind it, started the duty's timer again so that the
update never ended, and left histories that no worker replays (issue 122).
Correctness comes first. The trade: each task replays its history whole, so
the time of a task grows with the update's history; 200 transfers sent one
behind another to one update took several times as long as with kept runs,
which issue 122's pull request measures.

**What would change it:** a change that wins the time back and keeps every
task's judgment at its own time, held by a stack case that sends a query of
its own to an open update behind a stopped worker as well as by the two cases
of a read under way: such as kept runs that no query of any client can pass
over ahead of a task; or an SDK whose query over a kept run hands no event to
the workflow's code ahead of its task.
