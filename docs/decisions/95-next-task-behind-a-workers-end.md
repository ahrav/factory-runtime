## 2026-12-21: An update's next task behind its worker's end, by the engine's task timeout and the worker's polls

**Decision:** the update's one start sets the workflow task's timeout to 2
seconds, where the engine's default is 10, and the worker's options ask the
SDK for at most 20 polls for workflow tasks, where its default asks 5. Each
is a constant of the code with its reason, a working value that the
maintainer adopts or sets otherwise; no command-line option and no
environment variable sets one, and no sweep chose them. The timeout stays
the engine's: a setting of its own timer, and no scheduler, timer or store
of the runtime's. It runs from the task's start, so, as 10 seconds before
it, it is an upper bound on the time behind a worker's end at which the
engine gives a task that it had handed to that worker to another worker's
poll, and a worker that runs takes the task up a poll behind that, about 2
seconds behind the end. A worker of this build keeps no run between tasks
and polls no queue of its own (the entry "The worker keeps no run of a
workflow between tasks"), so a task that the engine had not handed to the
ended worker stands on the task queue, where another worker's next poll
takes it. Neither value authorizes a use of the runtime. The 20 polls are a
second working value beside the one the issue's body names and its line
that leaves the pollers out: a ruling on this issue leaves the polls for
workflow tasks to be measured and taken or left, with their cost at rest,
and the maintainer adopts them or sets the SDK's again. A worker that polls
no queue of its own holds a fifth of them, at least 1, open on the task
queue: 4, where the SDK's default holds 1.

This pull request set as well, at first, the wait of a workflow task on the
worker's own queue (`sticky_queue_schedule_to_start_timeout`) to 1 second,
where the SDK's default is 10. That wait was written against a worker that
kept its runs, and it left with the landing of issue 122's first part:
behind it the worker polls no queue of its own, and the SDK sends the wait
with no task.

This entry replaces, in the entry of 2026-12-21 "SIGHUP stops the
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
behind the duty's end and refused. The first limit left with the worker's
kept runs; the second stands, and the 2 seconds shorten it. The trades: a
task that a worker holds longer than 2 seconds, as the replay of a long
history behind a restart can, times out and is tried again; the SDK
extends a task only while a local activity runs, and this workflow runs
none. With no kept run each task replays its history whole, and a task
that a poll took waits its turn in the worker behind the one run the
worker holds while its 2 seconds run, so where tasks reach the worker
faster than it replays them they can time out in its hands; the
comparisons at the merge with the worker that keeps no run count those
timeouts in the healthy load and in a burst of duty deadlines due
together, and the pull request's body holds the counts. The engine keeps
the 2 seconds for a task's first three attempts in a row and lengthens the
later ones, so the update goes on where a replay fits inside the 2 seconds
on its host or inside a later attempt, behind discarded ones; an event
that reaches the engine during an attempt, as an answer, starts that count
again, so where every replay outlasts the 2 seconds and answers keep
arriving, every attempt times out and the update stands. One run of an
update that keeps nearly the most answers the engine takes went on behind
a restart, behind at least one such timeout, with a worker that kept its
runs. A task that starts close ahead of a duty's or a request's deadline
and takes longer than the 2 seconds times out, and its retry reads the
deadline at its own later time: an end that would have counted ahead of
the deadline under the engine's 10 seconds can then read as past it. The
comparisons judge latency at its median and its p95, so a task timed out
and tried again in a healthy run can leave every judged figure as it was.
The 2 seconds hold for the updates this build starts, and one started by
an earlier build keeps the engine's 10. With kept runs, a burst of
thousands of duty deadlines due together was given out mostly by the one
poll that the SDK's default held on the task queue and ended later than at
the base, and with 20 polls sooner. With no kept run, the comparisons at
the merge read the 20 polls slower than the SDK's default under the
healthy load, in the time from a request's start to its result, with no
task timed out in either arm; a burst of duty deadlines due together ended
no sooner with them, and with tasks timed out in the worker's hands where
the default had none; and the recovery read alike with both. The 20 polls
stand for the maintainer to keep or to set to the SDK's default again.
Each worker holds its polls at
rest as well, each against the server's limit of a namespace's concurrent
polls, which no run sized, and the set value takes the worker out of the
poller autoscaling a namespace may offer. Measured, by runs whose figures
stand in the pull request's body alone: the recovery scenario, a healthy
load, a stop over a task in the worker's hands and a burst of duty
deadlines due together, with kept runs and again with none; the idle cost
and one restart of an update that keeps some 10,000 answers, with kept
runs. Not measured: the cost under saturation, the load at which tasks
time out in a worker's hands and the size of a replay that passes the 2
seconds as the values move, counts of polls other than the SDK's and 20
beyond one trial, and with no kept run the idle cost and the restart of an
update of many answers. A stopped worker still gives no task in hand back:
issue #87 closed with that task left to its timeout, issue #145 holds it,
and the registered case expects the failure until a change gives the task
back.

**What would change it:** a healthy run whose tasks time out under the
shorter bound, a replay that does not go on behind a restart, a burst or a
load that reads slower than its base, an SDK or a worker whose stop gives a
task in hand back, a worker that keeps its runs again, or the maintainer's
other values.
