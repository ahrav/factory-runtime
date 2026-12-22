## 2026-12-22: An application's heartbeat timeout is 30 seconds; an install's and a read's stay 3

**Decision:** an application runs under a heartbeat timeout of 30 seconds,
and an install and a read of the verifier keep 3 seconds; the close's install
and read keep their bound of 5 seconds from their schedule. Each is a working
value, the silence since the last heartbeat that the engine recorded: the
runtime promises no pause that an attempt rides out, and no wait counted from
a worker's death. This changes the entry "The update counts its attempts,
reads before it retries or replies, and closes behind a fence"
(`30-read-before-retry.md`) on one point, the heartbeat timeout of an
application. Nothing else of that entry changes: no second application opens
behind one of unknown end that no later version's install fences, what is
fenced stays as it is, no workflow task timeout is set, and an answer counts
by the task that reads it.

**Reason:** the engine counts a pause of its own, of its database or of the
worker's link to it, as the worker's silence. Over a working application a
pause of 4 seconds ended the attempt by the timeout of 3 seconds, the read
found the change absent and the update closed failed while the applier worked
on (issue 159). The record counts up to three attempts of each kind under a
version, each one attempt of the engine. Behind an application of unknown end
that no later version's install fences no further one starts, so a read that
finds the change absent closes the update failed, and one that finds it present
ahead of the request's deadline completes it. An install or a read of unknown
end is followed by its next attempt, where one is left, and that attempt
completed behind such a pause in the stack's runs of a pause over each; the
close's install and read have no next attempt. The price
is the time to see a worker that died over an application: the engine ends
that attempt up to 30 seconds behind its last recorded heartbeat, where it took
3. A worker killed just behind a heartbeat leaves its applier running. While no
later version is installed, a write that the applier makes then, as inside
those 30 seconds, can land as its own attempt's write, and a read behind the
attempt's end that states it present ahead of the request's deadline completes
the update with no second application. The timeout puts off neither that
deadline, nor a transfer, nor the attempt's 60 seconds, and once a later version
is installed the target refuses the write. That write is named, not prevented.

**What would change it:** a measured pause of the engine longer than 30
seconds that a working application is to ride out; a need to see a dead
worker's application sooner than that; or a pause of 4 seconds that an
install's or a read's next attempt does not ride out, which gives each of
them 30 seconds as well.
