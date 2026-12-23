## 2026-12-23: The rooms take workflow tasks alone, and one worker more of the process takes every activity

**Decision:** this entry changes two sentences of the entry "The worker serves
runs in four rooms, each one task or read at a time, and keeps none between
tasks" (`155-rooms-for-runs.md`), which stays as written. For "The rooms split
the number of the SDK's default of 100 activity slots, 25 each, and each room
past the first opens a connection of its own, since the SDK takes one worker of
a task queue on a connection; a room that fails asks the others to stop, and
the worker ends behind them" there stands now: the 4 rooms register the
workflows and no activity, so no room polls for one; a fifth worker of the SDK
on the same task queue registers the activities, with all 100 slots and a
connection of its own, and holds no run of a workflow; a room that fails stops
the other rooms and that worker at once, which waits for its commands as at a
signal, and the process then ends at status 1 with the line of the failure. For
its sentence that the worker process runs 4 workers of the SDK on the one task
queue, its rooms, there stands: 5, its rooms and the activities' worker. The
rooms' count, their one run and one task at a time and their empty cache stand.

**Reason:** the SDK's `run` returns behind a failure only once the activities of
that worker have ended, and the process learns of the failure there. So a room
that held activities kept its polls behind its failed run until its own
commands ended, up to 60 seconds: the engine handed it attempts that nothing
ran and of which the process said nothing, an application among them, which has
one attempt, so its update failed at `application` with no applier run; and an
action that rode out a refused write in such a room never heard the engine's
word that its update had ended. A room with no activity has nothing to wait for
and no poll that an attempt can reach. To have the SDK end a room's polls at
its failure asks for a part of it behind its feature `experimental`.

What it costs: every first attempt goes through a poll, where the engine handed
it to the room that scheduled it with that room's completed task (the server's
key `system.enableActivityEagerExecution`, on by default), and the server's CPU
time for each completed update rises by it, which the pull request measures and
which is taken for the lost applications it repairs; a process holds one
connection more; a first attempt can go to another process of the queue, a
worker of an earlier build among them, where a laying or a reply meets that
build's missing heartbeat at its first attempt and not from its second on
alone; and a failed room stops every room of its process at once, where the
others served on until the failed one's commands had ended.

What stays unbuilt: a bound on a failure of the activities' worker itself, as
where the server refuses its polls for longer than the 60 seconds for which the
SDK sends each again. Its run returns behind its own open commands, however long
they take, and until then the rooms serve on and schedule activities that
wait for another worker of the queue; the process then ends at status 1. The
fourth case of `tests/stack/failed_room.rs` shows it.

**What would change it:** an SDK that tells its caller of a failed run ahead of
its open activities' end, or that ends such a run's polls by itself; a form that
keeps a first attempt at the room that scheduled it and gives a failed room no
poll; or a failure of the activities' worker in use, which asks for
a stop of the rooms at that failure.
