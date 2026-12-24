## 2026-12-24: The activities' worker rides refused polls out, and its run does not fail over them

**Decision:** this entry changes the paragraph "What stays unbuilt" of the entry "The rooms take
workflow tasks alone, and one worker more of the process takes every activity"
(`240-rooms-take-workflow-tasks-alone.md`), which stays as written, and adds to its sentence on
the fifth worker: that worker takes the SDK's poller behavior that follows the server's word,
with 1 to 5 polls and 5 at first. For "a bound on a failure of the activities' worker itself, as
where the server refuses its polls for longer than the 60 seconds for which the SDK sends each
again. The process ends at status 1 behind that worker's open commands, however long they take"
there stands now: a refusal of that worker's polls fails no run of it; the worker sends each
refused poll again behind a pause of up to 12 seconds for as long as the refusal lasts, neither
ends nor says a line of it, and runs what waits once the server takes its polls again. For "Until
then the rooms serve on, and what they schedule waits for another worker, but for an attempt that
a poll out at the failure still takes, at most one a poll, which nothing runs" there stands:
while the refusal lasts the rooms serve on and what they schedule waits for a worker that polls,
this one among them, and no poll of the process takes an attempt that nothing runs. Its sentence
on an open action holds for the time of the refusal. A stop by signal while the refusal lasts
ends the worker at status 1 with the line of the failed polls, up to 70 seconds behind the
signal. For its two sentences on the cases there
stands: the fourth case of `tests/stack/failed_room.rs` holds the worker that serves on and runs
what waits, and the cases of `tests/stack/healed_link.rs` hold the same over waiting
applications, an open application and a transfer, and the stop while the polls are refused; the
first of them,
`a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again`, passes by
the repaired worker and no longer by the loss.

**Reason:** under the SDK's default behavior a poll's error reaches the loop that runs the
worker's activities and ends it. The SDK returns from that run only behind the worker's open
activities, and the worker's polls stand until then with no code behind them: an attempt that
one of them took, once the server took polls again, was run by nothing, and an application,
which has one attempt, failed its update at `application` with no applier run (issue 247). Under
the behavior that follows the server's word the SDK keeps a failed poll's error to itself and
polls again behind its pause, so that loop never ends over a refusal.

What it costs: a worker whose polls are refused for good no longer ends at status 1 and says
nothing of the refusal, where a supervisor read its end before; `updates` shows what waits on it.
The number of that worker's standing polls follows the server's word between 1 and 5, where 5
stood; no run measured it.

**What would change it:** an SDK that ends a failed run's polls by itself, or that tells its
caller of the failure ahead of its open activities' end; a need to end, or to say a line, where
polls are refused for good, which asks for a watch of the worker's own; a measurement of the
standing polls that shows a cost; or the form in which a room takes a first attempt with its
completed task, which brings a count of its own for the polls.
