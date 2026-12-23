## 2026-12-22: The worker serves runs in four rooms, each one task or read at a time, and keeps none between tasks

**Decision:** this entry adds to the entry "The worker keeps no run of a
workflow between tasks" (issue 122), which stays as written but for its
sentence that the worker holds one run at a time. The worker process runs 4
workers of the SDK on the one task queue, its rooms, a working value: each
keeps no run between tasks (`max_cached_workflows(0)`), has room for one run,
and takes one workflow task at a time (a fixed supplier of one workflow task
slot), so it polls for its next task or read once its task is done. The slot
frees as the room reports, ahead of the run's eviction, so a task taken in that
moment waits in the room for that eviction alone and behind no further read.
The rooms split the number of the SDK's default of 100 activity slots, 25
each, and each room past the first opens a connection of its own, since the
SDK takes one worker of a task queue on a connection; a room that fails asks
the others to stop, and the worker ends behind them. A task that the server
holds for the worker waits on the server, where its start-to-close timeout does
not run, and not in a room's hands; reads of one update that overlap take one
room each while each replays the history. While more reads overlap than there
are rooms, the server can hand a room that frees another read ahead of a task
of another update, whose duty's and request's deadlines run on; a speculative
task of a transfer keeps the server's own timeout to its start. A read's pass
is thrown away with its room's run as before, and a read of an open update
still reads as issue 122's entry says.

**Reason:** with one room and the SDK's 100 workflow task slots the worker
polled tasks of other updates while a run filled its room, and the core keeps
a read of a run with that run and asks only runs with no kept task to leave
(issue 155): ten overlapping reads of one update of some 3,000 events held
every other update's task in the worker's hands past its 10 seconds, and the
shipped example's answer could be read behind its duty's deadline. The pinned
SDK gives no way to keep a cache of several runs and empty it behind each
task: the core's eviction of a run on the language's request and the hook
behind each completion stand behind the SDK's feature `experimental`, and a
cache above 0 keeps its runs until it is full. Rooms of one task each keep
every task's judgment at its own time, as issue 122 asks, and give the rooms
that one update's reads leave free to the others.

**What would change it:** an SDK that empties a cache of several runs behind
each task or read, or the part of issue 122 in which a read travels on a
workflow task; a host on which 4 rooms cost more than they serve, which
`./bench.sh` shows for the ordinary workload and the stack case of overlapping
reads, run with fewer rooms, for reads; reads of one update that fill every
room for longer than a task of another update can wait inside its deadlines.
