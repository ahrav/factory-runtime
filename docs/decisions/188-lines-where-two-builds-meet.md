## 2026-12-24: What the commands say where two builds meet over one update

**Decision:** five lines name what stands and what to start, each on a signal
that its command already receives:

- `request`, in its three looks at the server's description of an update:
  where the open update's pending task stands at an attempt above 1, the line
  says so in the place of a result to come, sends its reader to `record` for
  why, and gives the way back where the worker cannot replay the update. The
  engine raises that attempt for a task that failed and for one that its
  worker did not return, so the line names both.
- `record` and `export`, by one function: a failed query whose message holds
  the library's tag of a replay's failure, `[TMPRL1100]`, ends at status 1
  under the word `invalid`; the server's refusal of a query over the update's
  failed task, a failed precondition told by its words `Workflow Task in
  failed state`, ends at status 3 with no word. Each names the request,
  carries the engine's message inside it and gives the way back.
- `request`, where the entry at the result's path reads as no result: the end's
  line and the refusal ahead of any connection carry the reader's reason. The
  first release's failed result reads so at its field `effect`.
- The worker's line at its start says whether the server ends a stopped
  worker's polls, by the capability in the answer to the worker's question for
  its namespace, and where it does not, the key to set and what a stop can
  lose. An answer that names no capabilities reads as a server that does not.
- `request`, where the update's reply failed and another request has the
  result's path, by its hold or its result: the line names that request, says
  that this update wrote nothing there, and gives the read of the target ahead
  of a new `id` with another `result`, with no cause in the engine's form. A
  refusal by another request's result names that request and tells nobody to
  move it away.

The way back is that of `docs/UPGRADING.md`: stop each worker of the build
that cannot replay the update, and start a worker of the build that carried it
last, which is the one that started it unless it had crossed before.

No status moves, and no command, field, query or call is added. This change
breaks no replay. The break of the first release's move stands as declared:
a later build reads the token of the call in a transfer's input, which the
first release does not send, and since the change of the engine's names a
worker of either group of builds takes no task of the other's update, so the
lines on a failed task are met between two builds on one side of that change.

**Reason:** issue 188. An update that another build's worker took stayed open
while `request` promised its result and `record` named a running worker as the
cure, and five readers who acted on those lines looked at a worker that ran.
Each of the signals was in the command's hands and dropped. The attempt alone
does not tell a killed worker from another build, so the act stands under its
condition.

**What would change it:** a promise of replay across builds, a library or a
server that words either failure otherwise, or a description that carries the
failure of the pending task.
