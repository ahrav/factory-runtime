## 2026-12-21: An update rides out refused writes: two kinds of activity, one rule each, and an end of `request`

**Decision:** the activities fall in two kinds, and each kind has one rule.

The runtime's own writes, the laying of an instruction, the resolution of an address and the
reply, have no count of attempts. One function builds their options from the due moment that
the record names: a laying runs to the duty's deadline while that deadline would hand the duty
to the successor, and to the request's otherwise; the resolution to the request's; the reply,
whose equal retry counts as written, with no bound. The engine tries again 1 second behind the
first try, doubling, up to 30 seconds, and the resolution's attempts of 5 seconds 1 second
apart with no growth, so they are tried to within one interval of the request's deadline (issue
120). Where the engine ends the tries at the bound, the driver hands the record no end, and the
deadline's timer ends the stage or the holder's turn. Tried again: a system error on the
runtime's own files, and a file that stands with its sync unconfirmed. Ended at once, the same
at every attempt: a reader's refusal, an entry that stands at a publication's name, a link
where the runtime expects its directory, a name too long for the file system, and a holders
file that names no holder of the address.

An action on the target, an install, an application, a read of the verifier, and the close's
install and read, keeps the rule of issue 30 whole: one engine attempt under the heartbeat,
each an entry of the record, counted by the record, a read before a retry, the fence behind an
unknown end, the close, and their bounds, 60 seconds from the attempt's start and 5 from the
schedule in the close. The engine never starts such an activity a second time, and the record
alone lets a further one start. Inside its one attempt the activity rides out a write that the
file system refuses ahead of the command's start: where the making of the attempt's directory
or files fails by a system error that time can cure, or the start is refused for want of a
resource, it makes them again 1 second later while the attempt's allowance stands, the time the
engine allowed the attempt counted on the worker's monotonic clock from the hand-over of its
work to a thread, which the stage's entry checks, and the engine, by its answer to the attempt's
heartbeat, still holds the attempt, each asked ahead of each further making and behind each wait.
No command has started, so nothing is repeated; where the allowance ends first, the attempt
fails as one whose command did not start, and the record counts it as any attempt. One clock
ends an attempt: a second clock, as the engine's deadline on the wall clock, would let a command
start behind the end that the allowance sees. A name too long for the file system, a link
where the runtime expects its directory, a program that does not stand or may not be run, and a
command with no word end the attempt at once, the program and the reason standing in the
attempt's output log where the command cannot start. A run that the runner lost behind its
start, where the limit's timer did not start or the wait for its process failed, ends the
attempt `unknown`, as one stopped at its limit: the lost command can still write, so no further
application may start behind it.

`request` waits no longer than the request's deadline and 12 seconds, counted from ahead of its
start of the update, and ends at status 3 where the outcome is not known; the update goes on
behind it, and a later `request` of the same file starts nothing and says how it stands. The
readers hold an owner's and a successor's name to the 200 bytes of an id.

The working values: 1 second, doubling, 30 seconds, and 1 second with no growth for the
resolution; 60 seconds an attempt of a write of the runtime's own and 5 one of the resolution;
1 second between two makings of an attempt's files; 12 seconds of `request`'s wait.

This takes no guard of one start from the disk: an earlier attempt's output log is no reason
for an application to end, and no file of an attempt records how a run ended. Pull request 67's
record holds that an application starts once and counts every read.

**Reason:** a write that the file system refuses for a while, as a directory that takes no name,
ended the first increment's update for good, and `request` waited with no end. The engine's
retries and timers carry the tries of the runtime's own writes, whose equal retry is harmless,
and the record's deadlines bound them, so a stage ends by its deadline and no earlier. An action
on the target can change the target in part, so the engine's record of a started activity is
the one guard of a start that a loss of power cannot take, and one count of reads stands in one
place, the record; the riding-out inside one attempt repeats nothing, since no command started.

**What would change it:** a target whose applier may run twice, which would let the engine try
an application again; a measured cost of the engine's spacing against a deadline of a few
seconds; a refusal of the runtime's files that outlasts an attempt's 60 seconds as a common
case; or a caller that needs `request` to join an open update.
