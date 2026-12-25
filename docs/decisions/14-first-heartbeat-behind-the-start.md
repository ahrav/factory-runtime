## 2026-12-25: An activity's first heartbeat comes one interval behind its entry

**Decision:** an activity that heartbeats (an install, an application, a read, the laying of an
instruction and the reply) records its first heartbeat one interval, 1 second, behind the
attempt's entry, where its code starts on the worker, or at once where its work ahead of its
heartbeats took longer, and one each second behind that until the work that they cover ends. It
records none at its start, so work that ends inside a second sends no heartbeat. For a laying and
a reply that work is the whole write with the admission of the request; for an install, an
application and a read it stands behind the admission and holds the makings of the attempt's
files, an application's take of its hold, the command and the reading of its evidence. The
interval, the heartbeat timeouts of 3 seconds and, for an application, of 30, what a heartbeat
carries and every command of the workflow stand. This changes one sentence of the entry "A laying
and a reply heartbeat, so a killed worker holds neither for its 60 seconds"
(`183-heartbeat-for-a-laying-and-a-reply.md`): where it says that the laying of an instruction and
the reply "heartbeat each second, from ahead of the look-ups of the request's paths until their
write ends", they heartbeat each second from one second behind their entry, which
stands ahead of those look-ups, until their write ends. The price that entry names, "a heartbeat
at the start of each laying and each reply", is paid no more; the entry stays as written on every
other point.

**Reason:** the engine counts a heartbeat timeout from the attempt's start until it records a
heartbeat, and from the last heartbeat it recorded behind that. So a heartbeat at the start told
it nothing that the start had not told it, and each one cost the engine's database a write
transaction of the update's state: one for each laying, install, application, read and reply of
each update. A worker that dies with no heartbeat recorded loses its attempt one timeout behind the
attempt's start, and one that dies later loses it one timeout behind its last heartbeat, as
before. The change has one price. A second of the timeout's room at an attempt's start is not
one, as it would be with a first wait counted from the start of the thread that heartbeats: that
leaves the look-ups of an install and of a read 2 of their 3 seconds and loses a living worker an
attempt that it kept. The wait counts from the entry, so a first heartbeat whose moment has
passed when that thread starts is recorded at once, as each was ahead of this change, and the
timeout stands for what it stood for: the task's way to the
worker, the start of the thread that heartbeats, the heartbeat's way back and, for an install, an
application and a read, the admission of the request with the look-ups of its paths, which a slow
file system can hold. Work of a living worker that is still open when the engine reads the timeout
with no heartbeat recorded loses the attempt; work that has ended by then does not. What is left
of that second: where the work ahead of the thread takes under a second, the task's way to the
worker and the heartbeat's way back have the timeout less a second between them. The price is
the engine's early word. An attempt learns that the engine let it go from a heartbeat's answer,
and the answer to the heartbeat at the start could come inside the first second, by no promise: to
the check at an application's command behind a take of its hold that took time, and to the checks
around a first making that was refused. Those checks now read no answer ahead of the first
heartbeat's, which is sent a second behind the entry or later and answered later.

**What would change it:** an engine that counts the timeout of an attempt with no heartbeat from
elsewhere than the attempt's start; the stack's case of a worker killed ahead of its laying's first
heartbeat holds that such an attempt is lost no sooner than its timeout and that its update
completes inside 15 seconds of the kill, and shows no smaller difference. Look-ups of a request's
paths, or a task's way to the worker, that take seconds as a common case, where the admission of
an action would go under its heartbeats as a laying's does. Or a check inside an attempt's first
second that must have the engine's word, where a start on the attempt's start alone is not enough.
