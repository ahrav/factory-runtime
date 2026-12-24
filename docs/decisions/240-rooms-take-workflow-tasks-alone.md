## 2026-12-23: The rooms take workflow tasks alone, and one worker more of the process takes every activity

**Decision:** this entry changes two sentences of the entry "The worker serves
runs in four rooms, each one task or read at a time, and keeps none between
tasks" (`155-rooms-for-runs.md`), which stays as written. For "The rooms split
the number of the SDK's default of 100 activity slots, 25 each, and each room
past the first opens a connection of its own, since the SDK takes one worker of
a task queue on a connection; a room that fails asks the others to stop, and
the worker ends behind them" there stands now: the 4 rooms register the
workflow and no activity, so no room polls for one, and each past the first
keeps a connection of its own; a fifth worker of the SDK on the same task queue
registers the activities, with all 100 slots and a connection of its own, and
holds no run of a workflow; a room that fails stops the other rooms and that
worker at once, which waits for its commands as at a signal, and the process
then ends at status 1 with the line of the failure. For its sentence that the
worker process runs 4 workers of the SDK on the one task queue, its rooms,
there stands: 5, its rooms and the activities' worker.

**Reason:** the SDK's `run` returns behind a failure only once the activities of
that worker have ended, and the process learns of the failure there. So a room
that held activities kept its polls behind its failed run until its own
commands had ended: the engine handed it attempts that nothing ran and of which
the process said nothing, an application among them, which has one attempt, so
its update failed at `application` with no applier run; and an action that rode
out a refused write in such a room never heard the engine's word that its
update had ended. A room with no activity has nothing to wait for and no poll
that an attempt can reach. To have the SDK end a room's polls at its failure
asks for a part of it behind its feature `experimental`.

What it costs: every first attempt goes through a poll, where the engine could
hand it to the room that scheduled it with that room's completed task (the
server's key `system.enableActivityEagerExecution`, on by default), and the
server's CPU time for each completed update rises, which the code traces to
those polls and no run measured apart. An application's one attempt that is
handed out in the moment in which a signal or a failed room ends its worker's
polls can be lost, and its update then fails with no applier run (README, "The
worker and its stop"); one handed over with its task met no such poll. A process
holds one connection more. A first attempt can go to another process, a worker
of an earlier build among them, where a laying or a reply now meets that build's
missing heartbeat at its first attempt as well. A failed room stops every room
of its process at once.

What stays unbuilt: a bound on a failure of the activities' worker itself, as
where the server refuses its polls for longer than the 60 seconds for which the
SDK sends each again. The process ends at status 1 behind that worker's open
commands, however long they take. Until then the rooms serve on, and what they
schedule waits for another worker, but for an attempt that a poll out at the
failure still takes, at most one a poll, which nothing runs; and an open action
hears no word of the engine, so one that has started no command can start it
behind its update's end, inside its own 60 seconds. The fourth case of
`tests/stack/failed_room.rs` shows the end and the wait where all are refused, and
`a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again`
of `tests/stack/healed_link.rs` passes only while the loss of such an attempt
stands, whose repair issue 247 tracks. That case tries up to three times, since
a race of the SDK's polls decides whether a try loses an attempt.

**What would change it:** an SDK that tells its caller of a failed run ahead of
its open activities' end, or that ends such a run's polls by itself; a form that
keeps a first attempt at the room that scheduled it and gives a failed room no
poll; or a failure of the activities' worker in use.
