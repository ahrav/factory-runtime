## 2026-12-22: An activity reads its update's request back from the engine

**Decision:** this entry changes "A request has one form and one reader". The carried form, the
request file's path and its text, stands in an update's history once, as the workflow's input, and
no activity's input holds it. An activity's input names what the record names of its action alone:
a laying's holder and version, an install's and an application's version, a reply's answerer and
end; a resolution and a read of the verifier are handed nothing. Each activity reads the carried
form back from the engine at its start, as the one payload of the input of the first event of its
own run, and reads it by the one reader as before, so the version and every rule still travel with
the request.

A call that has no answer, by an error of the transport or by its time, is made again inside the
attempt while the attempt's latest start stands; any other refusal fails the attempt at once. The
latest start is the lesser of the attempt's heartbeat timeout and what is left of its bound, on the
worker's monotonic clock from the hand-over of its work; the engine's zero means no heartbeat
timeout. It bounds the read-back and the check on entering a stage, and no command's start: the
riding-out of a refused making goes on to the attempt's own bound while its heartbeats reach the
engine. Behind the latest start the attempt fails with nothing made.

This entry also changes "A duty's moves are counted, so that its update keeps room for its reply":
an input is taken at 2,048 bytes whatever the request, so a duty has 2,000 moves. It leaves the
bound of "A request's text holds at most 192 KiB" as it stands: the text still stands in the
workflow's input and, escaped twice, in the read-out, and no longer in a reply's input, whose
payload that entry's reason names. The cap of the read-out stays as well.

**Reason:** each install, laying, application, read and reply wrote the text into the history
again, twice for each move of the duty, and a worker that keeps no run replays the whole history at
every task, so the text's size times the duty's moves set a task's time and the room under the
engine's bounds. The start's input is the text that the workflow's reader accepted: the engine
holds it for the run's life, every worker of the namespace reaches it, and it does not change with
the file at the request's path. Three other ways were weighed. The file read again under a digest
stops an update whose file changed or went behind the start, against the contract's part 6. A copy
beside the result stands in a directory that the update's own commands write, and needs an action of
its own ahead of every other. The engine's memo holds the text a second time and returns it with
every description of the update. An attempt that waited for its request past its heartbeat timeout
could start a command behind an end that the engine had already recorded, so the read-back ends
there. The price is one call to the engine at each activity's start.

**What would change it:** an activity's host that cannot reach the engine's frontend; a first page
whose time grows with the history; or a start whose input is not the request's file.
