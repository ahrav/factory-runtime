## 2026-12-22: The workload's figures come from runs whose kill, windows and answers the driver held

**Decision:** the harness gives a run no line where it cannot say what the
run's figures stand on. The recovery's kill is read between two readings of
the clocks no more than 1 ms apart on the monotonic clock, with the worker
read running between them, and its moment is the later one of the wall
clock. The audit counts an activity open at
the kill where it was scheduled by the later reading and not ended by the
earlier. An attempt that its worker reported completed, failed or cancelled
has ended. One that the server timed out, and an activity that was retried,
stand open until the start-to-close timeout behind the last attempt's start.
An end with no attempt's start recorded ends the activity, which holds while
the runtime retries no activity that starts a command.
A command that ran under the worker at its kill is a fault whatever the
histories record; a process that an ended command had left to the run by
then is none. The first reading of a meter's window takes no more than 50
ms, and the last returns no more than 50 ms behind the window's end; the idle
window, with that bound behind it, ends ahead of both of its request's
deadlines. An answer that the server refused as sent to no open workflow is
forgiven only where the update's history records its workflow's close, and no
other refusal is. The entry of 2026-12-21, "The
recovery's kill waits for the owner's answers that are due", says that the
kill "falls up to the owner's delay behind the arrival window's end"; it
reads now that the kill falls no earlier than the owner's delay behind the
appearance of the instruction of each update open at it, and stands behind
each start's reply and behind the settle's own passes,
with no bound stated from the window's end, which corrects the sentence to
the code and changes no rule of the workload. The workload's identifier
stays `dashboard-update-2`.

**Reason:** each of these runs printed a figure that something outside the
measured work could have moved. 1 ms is the bound to which the harness holds
its own pair of clock readings, and the next worker completes no workflow
task so soon behind the kill, so no activity of its making stands between the
two readings. 50 ms is the lead that the definitions give the start of the
readings, so no reading at a window's end is held more loosely than one at
its start. The server records a started attempt's cancellation by the
worker's report alone, where its timeout is its own and does not tell that
the command ended. A command that runs behind its attempt's end stands in no
history, so the run reads its own processes for it. A repair here refuses a
run, or waits where the audit would refuse it, or reads the next census where
two differ, so no figure of a valid run means anything else than before.

**What would change it:** a worker that completes a workflow task within a
millisecond of its start; a host on which a reading of the groups' CPU time
takes a large part of 50 ms; a server that records a started attempt's
cancellation without its worker's report; or a retry of an activity that
starts a command.
