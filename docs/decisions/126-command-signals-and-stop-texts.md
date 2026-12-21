## 2026-12-21: A failed look or a refused signal leaves no command unbounded or unread, and the stop's texts say what the code gives

**Decision:** this entry adds to the entry of 2026-12-21, "SIGHUP stops the
worker, a command's group ends with its leader, and what the stop relies on",
which stays as written, and keeps its worker-only stop, its operator's grace,
its wait for the leader alone and its reliance on the server's key. Where the
runner's look at a command's leader fails by another error than ECHILD, it
sends SIGKILL to the group ahead of its final wait, joins the timer ahead of
the reap, and returns the look's error also where the signal or the wait fails
as well; behind ECHILD it sends no signal, since the id can name a later group.
A timer that does not start keeps its error first in the same way. The runner
reads the result of every signal to a group: a refused signal at the limit is
an error of the run where the command then ends, not a stop at the limit; a
refused signal at the leader's own end fails the run with the signal's error in
its message, also behind an exit at 0, which then names no evidence, while an
exit at 3 with evidence stays a refusal at the target. An error behind the
command's start (`RunError::Unstopped`) is told from one ahead of it (`Io`),
and an application that meets it, or whose leader-end signal was refused, ends
`unknown`, so the record's rule opens no further application behind it unless
a later version's install fences it. No timer's duration, retry policy or
attempt count changes, and the stop's handlers stay where they stand, behind
the connection. The README, the usage text, the comments of `worker`, `run` and
the workflow's module, and parts 5, 6 and 9 of `docs/contract/v0.md` say
"sends SIGKILL" where they said "kills" or "stops": the signal ends a process
once the kernel delivers it, and neither the leader's end, the release of an
activity's slot nor a stopping worker has the 60 seconds' deadline. They state
the stop's boundary as part 6 does (the handlers stand behind the connection,
the inherited disposition holds ahead of them, and a drain is no promise of an
exit at 0), a standing poll that can still hand a stopped worker a task, the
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
stood above the bound.

**What would change it:** a host on which the runner's look or its signal is
refused in the ordinary course, which asks for an outcome of its own for such
a run; a need to tell an install's or a read's error behind its start from one
ahead of it; a wait for every process of a group, which the earlier entry
declined; or handlers installed ahead of the connection, which this entry
leaves where they stand.
