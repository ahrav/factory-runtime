## 2026-12-22: A cancel request is taken as the request's deadline

**Decision:** a cancel request that a client of the server sends to an update reaches its record as
one event, which a stage that fails takes once: the driver hands it over in each task from the one it
came in, and a duty that closes or is closed passes it over. Where a stage runs, the event fails that stage as a task at the request's deadline
does, and it changes nothing else: an assignment with no application behind it replies at once,
and over an action that is open or of uncertain end the update closes, by the next version's
install, the read and the reply. Every activity takes a cancellation token that is not the run's, as the
timers and the waits do, so the request reaches nothing but the record. This changes the entry on the token of a dropped run's
activities (issue 176), whose one token was a child of the run's: it has no parent now, which frees
a dropped run as well. In its task the
event stands behind the answers and the transfers, which the engine hands over first, and ahead of
the ends; with no message in its task it stands ahead of a handoff that is due. Where an answer of
its own task counted and no application started, the failed stage is the assignment; where a
transfer or a handoff of its own task took a version, the version stands and its install, which no
driver started, is no entry of the record. On a duty that a resume took up from a checkpoint
(`52-resume.md`) the event does what the request's deadline does there: it leaves an open install of
the resume to its end and is taken in the task that reads that end; with none open and none returned
it ends the duty with no result and no reply; and in the resumed workflow's first task the close takes
the version that the resume, or a handoff that is due, would have taken, also behind a message that
read the deadlines first, since such a duty takes one version until an install has returned. A duty
that a message of its own task began to close, by
reading the request's deadline, keeps its close's install, since the event changes nothing of a duty
that closes. In a first task that holds the request, the driver starts nothing ahead of it. The
read-out gains no field: a cancelled duty reads as one that its deadline ended, at an earlier moment, and a laying that the
request stopped naming ahead of its end is listed as failed, as that deadline lists it, with the
reason that a cancel request came ahead of its end. There is no withdrawal command and no rollback.

**Reason:** an activity with no token of its own takes the workflow's cancellation, so a cancel
request cancelled the close's install, its read and the reply, and the update ended with no result
over a target that an application could still change (issue 90, #49's C27 and #67's C70). The
request's deadline is the one end of an update that already states what stands: it fences, reads and
replies, and its rules are held by the walk. Weighed and set aside: a request that is passed over,
which leaves a client's cancel with no effect; and a state or a result of its own, which adds a
value to files that every reader refuses by name.

**What would change it:** a command of the runtime that withdraws a request, whose result would
have to be told from a missed deadline; or a target that can undo an application.
