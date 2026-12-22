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
behind an attempt of unknown end, what is fenced stays as it is, no workflow
task timeout is set, and an answer counts by the task that reads it.

**Reason:** the engine counts a pause of its own, of its database or of the
worker's link to it, as the worker's silence. Over a working application a
pause of 4 seconds ended the attempt by the timeout of 3 seconds, the read
found the change absent and the update closed failed while the applier worked
on (issue 159). An application has one attempt, so a lost one fails the update;
an install and a read have three under a version, and their next attempt rides
such a pause out, which the stack's runs of a pause over each show. The price
is the time to see a worker that died over an application: the engine ends
that attempt up to 30 seconds behind its last recorded heartbeat, where it took
3. A worker killed just behind a heartbeat leaves its applier running, and a
write that the applier makes inside those 30 seconds lands as its own
attempt's write: the read behind the timeout states it present. That write is
named, not prevented.

**What would change it:** a measured pause of the engine longer than 30
seconds that a working application is to ride out; a need to see a dead
worker's application sooner than that; or a pause of 4 seconds that an
install's or a read's next attempt does not ride out, which gives each of
them 30 seconds as well.
