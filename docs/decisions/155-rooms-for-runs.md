## 2026-12-22: The worker serves runs in four rooms, each one task or read at a time, and keeps none between tasks

**Decision:** this entry adds to the entry "The worker keeps no run of a
workflow between tasks" (issue 122), which stays as written but for its
sentence that the worker holds one run at a time. The worker process runs 4
workers of the SDK on the one task queue, its rooms, a working value: each
keeps no run between tasks (`max_cached_workflows(0)`), has room for one run,
and takes one workflow task at a time (a fixed supplier of one workflow task
slot), so it polls for its next task or read once its task is done, and its
run leaves at once behind it. The
rooms share the 100 activity slots of the SDK's default, 25 each, and each
room past the first opens a connection of its own, since the SDK takes one
worker of a task queue on a connection. A task that the server holds for the
worker waits on the server, where no timeout of the task runs, and not in a
room's hands; reads of one update that overlap take one room each while each
replays the history, and the other updates' tasks take the next free room.

**Reason:** with one room and the SDK's 100 workflow task slots the worker
polled tasks of other updates while a run filled its room, and the core keeps
a read of a run with that run and asks only runs with no kept task to leave
(issue 155): ten overlapping reads of one update of some 3,000 events held
every other update's task in the worker's hands past its 10 seconds, and the
shipped example's answer could be read behind its duty's deadline. The pinned
SDK gives no way to keep a cache of several runs and empty it behind each
task: the core's eviction of a run on the language's request and the hook
behind each completion stand behind the SDK's feature `experimental`, and a
cache above 0 keeps its runs until it is full. Several rooms of one task each
keep every task's and every read's judgment at its own time, as issue 122
asks, and give the rooms that one update's reads leave free to the others.

**What would change it:** an SDK that empties a cache of several runs behind
each task or read, or the part of issue 122 in which a read travels on a
workflow task; a host on which 4 rooms cost more than they serve, which a
comparison of `./bench.sh` shows; reads of one update that fill every room
for longer than a task of another update can wait inside its deadlines.
