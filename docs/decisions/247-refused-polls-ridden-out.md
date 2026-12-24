## 2026-12-24: The activities' worker rides refused polls out, and its run does not fail over them while it serves

**Decision:** this entry changes the paragraph "What stays unbuilt" of the entry "The rooms take
workflow tasks alone, and one worker more of the process takes every activity"
(`240-rooms-take-workflow-tasks-alone.md`), which stays as written, and adds to its sentence on
the fifth worker: that worker takes the SDK's poller behavior that follows the server's word,
with a poller target of 1 to 5 and 5 at first. For "a bound on a failure of the activities'
worker itself, as where the server refuses its polls for longer than the 60 seconds for which
the SDK sends each again. The process ends at status 1 behind that worker's open commands,
however long they take" there stands now: while that worker serves, a refusal of its polls fails
no run of it. By a status that the SDK does not mark, such as PERMISSION_DENIED, the SDK's
client sends the poll again 10 seconds behind each refusal that reaches it up to 60 seconds
behind that poll's first, and the SDK's poller keeps the first later refusal to itself and
polls anew behind a pause of its own, at most 10 seconds with a spread of a fifth, for as long
as the refusal lasts; by RESOURCE_EXHAUSTED, CANCELLED or DEADLINE_EXCEEDED, which the SDK
marks for its scaling of polls, the client sends no poll again and the poller pauses and polls
anew; and an error that the client retries inside itself, such as UNAVAILABLE, does not reach
the poller. The worker neither ends nor says a line of the refusal,
and runs what waits once the server takes its polls again. For "Until then the rooms serve on,
and what they schedule waits for another worker, but for an attempt that a poll out at the
failure still takes, at most one a poll, which nothing runs" there stands: while the refusal
lasts the rooms serve on and what they schedule waits for a worker that polls, this one among
them, and no poll of a process that no signal and no failed room has stopped takes an attempt
that nothing runs. Its sentence on an open action holds where the server refuses the worker's
heartbeats and reports as well, but for its last words: the action's last check stood inside
its own 60 seconds, and the making and the syncs behind that check can start the command past
them (the README's "Attempts, the close and a rerun"). A stop is the exception, in two courses.
Behind a signal the first poll refused by an unmarked status that the client hands on, or one
that stands in its pause, gives the worker its error: the run of the activities ends there,
and the process ends at status 1 with the line of the failed polls, its first error, behind
its open commands; a poll refused by a marked status gives no error, and a worker with such
polls alone ends at status 0. Behind a failed room the run of the activities ends the same way
or by its drain, and the process ends at status 1 with the room's line, the first error, either
way. Without the server's key for a worker's polls the SDK races a poll in its hands against an
interrupt of its own, so a signal's stop can also end at status 0, where no failure reaches the
runtime. A poll that is still sent again behind the end of the activities' run can take an
attempt that nothing runs, where the server takes polls again before the process has ended. For its
two sentences on the cases there stands: the fourth case of `tests/stack/failed_room.rs` holds
the worker that serves on and runs what waits, and the cases of `tests/stack/healed_link.rs`
hold the same over waiting applications, an open application and a transfer, and the stop while
the polls are refused, as the fifth of `tests/stack/failed_room.rs` holds a room that fails
then; the first of them,
`a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again`, passes by
the repaired worker and no longer by the loss.

**Reason:** under the SDK's fixed behavior, its default where the namespace enrolls no worker
in the scaling of polls, a poll's error reaches the loop that runs the worker's activities and
ends it. The SDK returns from that run only behind the worker's open activities, and the
worker's polls stand until then with no code behind them: an attempt that one of them took,
once the server took polls again, was run by nothing, and an application, which has one
attempt, failed its update at `application` with no applier run (issue 247). Under the behavior
that follows the server's word the SDK keeps a failed poll's error to itself while the worker
serves and polls again behind its pause, so that loop does not end over a refusal ahead of a
stop.

What it costs: a worker whose polls are refused for good no longer ends at status 1 and says
nothing of the refusal, where a supervisor read its end before; `updates` shows the work that
waits, with no worker and no cause named. The target of that worker's polls follows the
server's word between 1 and 5, where the fixed behavior held 5, and a poll stands only where an
activity slot is free; no run counted the polls that stand. The behavior brings a periodic task
of the SDK to the worker, every 100 ms, also at rest. The setting holds for every namespace,
also one that would have enrolled the worker in the scaling of polls by itself. The loss stays
for a stopped worker, as above.

**What would change it:** an SDK that ends a failed run's polls by itself, or that tells its
caller of the failure ahead of its open activities' end, or that hands no kept error over at a
stop; a need to end, or to say a line, where polls are refused for good, which the SDK's own
warning of polls that keep failing, taken into the worker's lines, or a watch of the worker's
own would meet; a measurement of the standing polls that shows a cost, which a target of 5 to 5
would answer; or the form in which a room takes a first attempt with its completed task, which
brings a count of its own for the polls.
