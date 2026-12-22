## 2026-12-21: The runner signals the group behind a failed look, a refused signal is no pass, and the stop's texts say what the code gives

**Decision:** this entry adds to the entry of 2026-12-21, "SIGHUP stops the
worker, a command's group ends with its leader, and what the stop relies on",
which stays as written, and keeps its worker-only stop, its operator's grace,
its wait for the leader alone and its reliance on the server's key. Where the
runner's look at a command's leader fails by another error than ECHILD, it
sends SIGKILL to the group ahead of its final wait, joins the timer ahead of
the reap, and returns the look's error also where the signal or the wait fails
as well; behind ECHILD it sends none for that look, since the id can name a
later group, and a signal that the limit's timer sent earlier stands. Where the
limit's timer does not start, the runner sends the signal and drops its result,
and the timer's error is the one it gives. It reads the results of the timer's
signal and of the signal at the leader's end: a refused signal at the limit is
an error of the run where the command then ends, not a stop at the limit; a
refused signal at the leader's own end fails the run with the signal's error in
its message, also behind an exit at 0, which then names no evidence, while an
install or an application that ended at 3 with evidence stays a refusal at the
target. A signal that the host refuses, or that takes time, leaves the runner's
wait open. This fix was joined with
the change that landed ahead of it, whose entry, "An update rides out refused
writes", ends a run that the runner lost behind its start `unknown`, and one
variant carries each error of the runner's own wait, that change's
`RunError::Lost`:
a failed look, a limit's timer that does not start, a refused signal at the
limit where the command then ends, and a failed final wait. Behind such a
refused signal the look and the wait can both pass, and the runner gives up the
status for the signal's error: what is unknown of a lost run is what the
command's group did and can still do to the target. It is told from an
error ahead of the start (`Io`, `Unavailable`, `Unstartable`): inside its
attempt the activity makes a run again behind an `Io` that time can cure and
behind `Unavailable`, where the attempt has a bound, its allowance leaves time
and the engine has not let it go, so an error behind the
start that read as one of them could start the command twice. An install, an
application and a read whose run was lost each end `unknown`. A signal refused
at the leader's end, with the status in hand, ends the run `Failed`: there the
application alone ends `unknown`, and an install and a read end `failed`, and
name the evidence of a command that did not end at status 0 where that evidence
reads as text and its syncs pass. An end at status 3 with evidence is the one
exception to these ends, the `unknown` among them, for an install as for an
application: it stays `refused`, with its syncs passed or failed, and is not run
again.
Behind an application of either `unknown` the record's rule opens no further
one unless a later version's install fences it. The record keeps two reasons:
that the runner lost its command behind the start, and, for the refused
leader-end signal, that the group can run on. Against commit `bdd76f7`, the
head of the change that landed ahead as this fix was joined with it, no timer's
duration, retry policy or attempt count changes, and the stop's handlers stay
where they stand, behind
the connection. The README, the usage text, the comments of `worker`, `run` and
the workflow's module, and parts 5, 6 and 9 of `docs/contract/v0.md` say
"sends SIGKILL" where they said "kills" or "stops": the signal ends a process
once the kernel delivers it, and neither the leader's end, the release of an
activity's slot nor a stopping worker has a deadline. They tell the engine's
bound of an attempt from the command's limit, which is what is left of the
attempt's 60 seconds when the making that starts the command begins, counted on
the runner's own timer from behind the command's start; the time of an
application's take of its hold on the result's path (issue 77), ahead of its
first making, is not taken off. They state
the stop's boundary as part 6 does (each of the three signals keeps its
inherited disposition until its own handler is installed, one by one behind the
connection; a command whose wait stays open keeps the drain open; and status 0
is given where the drain completes), a standing poll that can still hand a
stopped worker a task, the
engine's attempt that a stopper's grace does not lengthen, and a script that
can handle or ignore a stop signal. The README tells an operator to run a
reaping init as a container's first process, with the worker as its child.

**Reason:** issue 126, from the review of pull request 99, and the
maintainers' two additions to it. A failed look skipped the signal and left the
final wait with no bound and its error able to replace the look's; three calls
dropped a signal's result, so a refusal read as a sent signal; an I/O error
behind a command's start ended its application `failed`, so a read of absent
could open a second application beside a group that could still write; and
several sentences promised a deadline, a stop or an outcome that the code does
not give. The bound of 90 changed production lines decided the form of the
refusals: a refused signal at the leader's end is a `Failed` run that names
the signal's error, and an error behind the start a variant of its own, in
place of a payload carried inside `RunError::Io`, which by a draft's count
stood above the bound. At the join a lost install and a lost read took the
application's end, since on each of those courses the command's group can still
write.

**What would change it:** a host on which the runner's look or its signal is
refused in the ordinary course, which asks for an outcome of its own for such
a run; a need to end an install or a read behind a refused leader-end signal
`unknown`, as behind a lost run; a wait for every process of a group, which
the earlier entry
declined; or handlers installed ahead of the connection, which this entry
leaves where they stand.
