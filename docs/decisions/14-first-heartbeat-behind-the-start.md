## 2026-12-25: An activity's first heartbeat comes one interval behind its hand-over

**Decision:** an activity that heartbeats (an install, an application, a read, the laying of an
instruction and the reply) records its first heartbeat one interval, 1 second, behind the
hand-over of the attempt's work to its thread on the worker, or at once where more has passed
when its heartbeats start, and one each second behind that until the work that they cover ends. It
records none at its start, so an attempt that ends inside that second sends none. For a laying and
a reply that work is the whole write with the admission of the request; for an install, an
application and a read it stands behind the admission and holds the makings of the attempt's
files, an application's take of its hold, the command and the reading of its evidence. The
interval, the heartbeat timeouts of 3 seconds and, for an application, of 30, what a heartbeat
carries and every command of the workflow stand. This changes one sentence of the entry "A laying
and a reply heartbeat, so a killed worker holds neither for its 60 seconds"
(`183-heartbeat-for-a-laying-and-a-reply.md`): where it says that the laying of an instruction and
the reply "heartbeat each second, from ahead of the look-ups of the request's paths until their
write ends", they heartbeat each second from one second behind their hand-over, which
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
attempt that it kept. The wait counts from the hand-over, so a first heartbeat whose moment has
passed when that thread starts is recorded at once, as each was ahead of this change, and the
timeout stands for what it stood for: the task's way to the
worker, the start of the attempt's thread and of the thread that heartbeats, which a busy host
holds, the heartbeat's way back and, for an install, an
application and a read, the admission of the request with the look-ups of its paths, which a slow
file system can hold. An attempt of a living worker is lost where the engine reads the timeout
with no heartbeat recorded and no report of the attempt's end taken, also where its work has ended
by then and the report is on its way: the SDK's core sends that report only once a heartbeat that
is under way has its answer, as it did behind the heartbeat at the start. What is left
of that second: an attempt is lost that was kept only where the task's way to the worker and the
heartbeat's way back take 2 seconds or longer between them while all that stands behind the
hand-over, ahead of the heartbeats, takes under a second. The price is
the engine's early word. An attempt learns that the engine let it go from a heartbeat's answer,
and the answer to the heartbeat at the start could come inside the first second, by no promise: to
the check at an application's command behind a take of its hold that took time, and to the checks
around a first making that was refused. Those checks now read no answer ahead of the first
heartbeat's, which is sent a second behind the hand-over or later and answered later.

**What would change it:** an engine that counts the timeout of an attempt with no heartbeat from
elsewhere than the attempt's start; the stack's case of a worker killed ahead of its laying's first
heartbeat holds that such an attempt is lost no sooner than its timeout and that its update
completes inside 15 seconds of the kill, and shows no smaller difference. Look-ups of a request's
paths, or a task's way to the worker, that take seconds as a common case, where the admission of
an action would go under its heartbeats as a laying's does. Or a check inside an attempt's first
second that must have the engine's word, where a start on the attempt's start alone is not enough.
