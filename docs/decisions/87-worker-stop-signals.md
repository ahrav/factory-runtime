## 2026-12-21: SIGHUP stops the worker, a command's group ends with its leader, and what the stop relies on

**Decision:** this entry adds to the entry of 2026-12-20, "A command is stopped
at its attempt's timeout, and a stopped worker waits for its commands", which
stays as written. The worker takes SIGHUP as it takes SIGTERM and SIGINT: it
takes no new task, waits for the activities it runs, reports them and ends at
status 0. SIGUSR1 and SIGUSR2 keep their defaults, which end the worker at
once: the worker documents no convention for them. The worker's handler takes
the place of a disposition it was started with, so it takes SIGHUP as a stop
under `nohup` as well, and a worker that is to outlive its terminal is started
in a session of its own. The runner kills a command's process group at the
leader's end, by an exit at any status or by a signal, ahead of its read of
the leader's status, as it does at the attempt's 60 seconds: a command's work
ends with its leader, nothing of its group outlives the report of its end, and
a process that must outlive its command leaves the group. The stop goes to the
worker's process alone, and whoever sends it waits longer than a command's 60
seconds before it kills; the README names `KillMode=mixed` with
`TimeoutStopSec` above 60 seconds for systemd, and the tree ships no unit
file. The local stack sets the server's dynamic configuration key
`frontend.enableCancelWorkerPollsOnShutdown`, and the worker's stop relies on
that key for an activity task that the engine handed it in the moment of the
signal. A workflow task handed to the worker in that moment still waits the
engine's 10 seconds: the README states it, and shortening it is left to a
ticket of the performance milestone (issue 14).

**Reason:** the four courses of issue 87. SIGHUP kept its default, so a hangup
ended the worker at once over an open application: the applier, left running,
changed the target, nobody reported its attempt, and the update failed at
`application` behind a changed target, which is the outcome the earlier entry
waits on SIGTERM and SIGINT to prevent. Where a signal ended a command's
leader inside its 60 seconds, the run returned with its timer gone and nothing
signalled the group: its other processes ran on under a live worker with no
limit, and changed the target behind a reply that read `failed`. A stop sent
to the worker's whole control group ends the applier with the worker, and no
wait in the worker protects a command that receives the signal itself. With
the server's key unset the SDK ends a stopped worker's polls at the signal,
and an activity task that the engine had handed to such a poll was neither run
nor given back: the engine held it as started for its 60 seconds. With the key
the server ends those polls and the worker waits for each, so it runs and
reports the task. The key leaves the workflow task as it was, by the SDK's
own stream of workflow tasks, which the runtime does not change.

**What would change it:** a command that must leave a process of its group at
work behind its leader's end; a convention for SIGUSR1 or SIGUSR2; a worker
that must keep a SIGHUP it was started to ignore, which asks for a read of the
disposition at its start; an SDK whose stopped worker completes or gives back
a workflow task it was handed; or a server that ends a stopped worker's polls
with no key set.
