## 2026-12-25: An activity's first heartbeat comes one interval behind its start

**Decision:** an activity that heartbeats (an install, an application, a read, the laying of an
instruction and the reply) records its first heartbeat one interval, 1 second, behind the start of
its work, and one each second behind that until the work ends. It records none at its start, so a
write or a command that ends inside a second sends no heartbeat. The interval, the heartbeat
timeouts of 3 seconds and, for an application, of 30, what a heartbeat carries and every command
of the workflow stand. This changes one sentence of the entry "A laying and a reply heartbeat, so
a killed worker holds neither for its 60 seconds" (`183-heartbeat-for-a-laying-and-a-reply.md`):
where it says that the laying of an instruction and the reply "heartbeat each second, from ahead of
the look-ups of the request's paths until their write ends", they heartbeat each second from one
second behind the start of their work, which stands ahead of those look-ups, until their write
ends. The price that entry names, "a heartbeat at the start of each laying and each reply", is
paid no more; the entry stays as written on every other point.

**Reason:** the engine counts a heartbeat timeout from the attempt's start until it records a
heartbeat, and from the last heartbeat it recorded behind that. So a heartbeat at the start told
it nothing that the start had not told it, and each one cost the engine's database a write
transaction of the update's state: one for each laying, install, application, read and reply of
each update. A worker that dies with no heartbeat recorded loses its attempt one timeout behind the
attempt's start, and one that dies later loses it one timeout behind its last heartbeat, as
before. The price is a second of the timeout's room at an attempt's start. What stands between the
start that the engine records and the start of the heartbeats, the task's way to the worker and,
for an install, an application and a read, the reading of the request, has the timeout less one
second where it had the timeout: a living worker that takes longer than that over it loses the
attempt. And an attempt hears the engine's word, which a heartbeat's answer brings, from one
second behind its start: a further making of an action's files reads that word no sooner, since
it stands a second behind the making ahead of it.

**What would change it:** an engine that counts the timeout of an attempt with no heartbeat from
elsewhere than the attempt's start, which the stack's case of a worker killed ahead of its laying's
first heartbeat would show; a reading of the request, or a task's way to the worker, that takes
seconds as a common case; or a use of the engine's word inside an attempt's first second.
