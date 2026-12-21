## 2026-12-21: An update's next task behind its worker's end, by two of the engine's timers and the worker's polls

**Decision:** the worker's options set the wait of a workflow task on the
worker's own queue (`sticky_queue_schedule_to_start_timeout`) to 1 second,
where the pinned SDK's default is 10, and hold at most 20 polls for workflow
tasks, where the SDK's default holds 5; the update's one start sets the
workflow task's timeout to 2 seconds, where the engine's default is 10. Each
is a constant of the code with its reason, a working value that the
maintainer adopts or sets otherwise; no command-line option and no
environment variable sets one, and no sweep chose them. Both waits stay the
engine's: two settings of its own timers, and no scheduler, timer or store
of the runtime's. The first runs from the task's scheduling, the second from
its start, so each, as 10 seconds before them, is an upper bound on the time
behind a worker's end at which the engine gives the task to another worker's
poll: at most 1 second where the task stood on the ended worker's own queue,
at most 2 where the engine had handed it to that worker. A task that the
engine schedules behind a kill, which the server still routes to the killed
worker's own queue for a while behind its last poll, moves 1 second behind
its own scheduling. A worker that runs
takes the task up a poll behind that, about 1 or 2 seconds behind the end.
Neither value authorizes a use of the runtime. The 20 polls are a third
working value beyond the two the issue's body names and its line that
leaves the pollers out: a ruling on this issue leaves the polls for
workflow tasks to be measured and taken or left, with their cost at rest,
and the maintainer adopts them or sets the SDK's again.

This entry replaces, in the entry of 2026-12-21 "A transfer is one update, and one task
reads in one order", the words "since a task can wait 10 seconds on the sticky queue of a killed
worker, the SDK's default and no lower bound on every call": behind a
killed worker the engine gives such a task to the task queue at most the
worker's 1 second behind the kill, or behind its own scheduling where it
was scheduled behind the kill, and the call timeout keeps its 15
seconds as a margin over that, which is no lower bound on every call.

This entry also replaces, in the entry of 2026-12-21 "SIGHUP stops the
worker, a command's group ends with its leader, and what the stop relies
on", the sentence "A workflow task handed to the worker in the moment of the
signal still waits that task's timeout, 10 seconds by the server's default:
the README states it, and shortening it is left to a ticket of the
performance milestone (issue 14).": such a task waits that task's timeout,
the 2 seconds that the update's start sets, which the README states.

**Reason:** the workload's first baseline named the limit in the runtime's
own options: behind a kill, an update's next task waited out the SDK's
default on the killed worker's own queue, which the worker did not set; and
a worker stopped by SIGTERM over a task the engine had handed it ends at
status 0 without giving the task back, so the update stood until the
engine's task timeout, and an answer sent inside a short duty was read
behind the duty's end and refused. The trades: the engine's timer does not
ask whether the worker lives, so a task that waits longer than 1 second on
a busy worker's own queue moves to the task queue as well, and the server
gives a query that it sends to the worker's own queue, as `record`'s, the
same 1 second there before it asks the task queue. With the SDK's 5
polls, 1 of which serves the task queue, a burst of thousands of duty
deadlines due together was then given out mostly by that one poll and ended
later than at the base: the shorter wait alone made the burst slower. With
20 polls, 4 serve the task queue and the burst ends sooner than at the
base, and the idle comparison read `inconclusive` in every figure. Each
worker holds its 20 polls at rest as well, each against the server's limit
of a namespace's concurrent polls, which no run sized, and the set value
takes the worker out of the poller autoscaling a namespace may offer. Past the
stack's limit tasks move all the same, and the cost under saturation is not
measured. A task that a worker holds longer than 2 seconds, as the replay
of a long history behind a restart can, times out and is tried again; the
SDK extends a task only while a local activity runs, and this workflow runs
none. The engine keeps the 2 seconds for a task's first three attempts in a
row and lengthens the later ones, so the update goes on where a replay fits
inside the 2 seconds on its host or inside a later attempt, behind
discarded ones; an event that reaches the engine during an attempt, as an
answer, starts that count again, so where every replay outlasts the 2
seconds and answers keep arriving, every attempt times out and the update
stands. One run of an update that keeps nearly the most answers the engine
takes went on behind a restart, behind at least one such timeout. A task that starts
close ahead of a duty's or a request's deadline and takes longer than the 2
seconds times out, and its retry reads the deadline at its own later time:
an end that would have counted ahead of the deadline under the engine's 10
seconds can then read as past it. The comparisons count updates and no
timed-out workflow task, and judge latency at its median and its p95, so a
task timed out and tried again in a healthy run can leave every judged
figure as it was. The 2 seconds hold for the updates
this build starts, and one started by an earlier build keeps the engine's
10; the 1 second holds where the worker that ended was of this build, which
sends it with each task it completes, and behind a worker of an earlier
build a task waits the SDK's 10. Measured, by runs whose figures stand in
the pull request's body alone: the recovery scenario, a healthy load, a
stop over a task in the worker's hands, a burst of duty deadlines due
together, the idle cost, and one restart of an update that keeps some
10,000 answers. Not measured: the cost under saturation, the load at which
the first bound fires and the size of a replay that passes the second as
the values move, counts of polls other than the SDK's and 20 beyond
one trial, whether a task timed out in the healthy runs, and the `record`
query under the 1 second. A stopped worker still gives no task in hand back: issue #87
closed with that task left to its timeout, no open issue holds it, and the
registered case expects the failure until a change gives the task back.

**What would change it:** a healthy run whose tasks time out under the
shorter bounds, a replay that does not go on behind a restart, a burst or a
load that reads slower than its base, an SDK or a worker whose stop gives a
task in hand back, or the maintainer's other values.
