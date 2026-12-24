## 2026-12-24: The allocation carries out its moves, asks and retirements as activities, and takes up an earlier build's run at its next task

**Decision:** the allocation's workflow starts what `open(record)` names, each item once, and hands
each end to the record's `task`. This entry takes the place of the sentences of "The allocation runs
one workflow a namespace, changed by `allocate` and read out by `allocation`" that it "starts no
activity or timer", and in "A duty tells the allocation where its request says so, and the
allocation's history turns with its record whole" a task that an answer, an activity's end or the
timer brings can turn the history as one that brings a change or a tell; the rest of both entries
and the queue stand. The activities run on
the allocation's own worker and queue, beside its workflow, and no further queue or worker comes.
That worker keeps the form that the rooms left in "The rooms take workflow tasks alone, and one
worker more of the process takes every activity": there an attempt that a failed room took and nothing
ran failed its update, where here a lost move is sent again and a lost laying is tried again.

A move is one activity that runs what the command `transfer` runs behind its connection: the same
update id, a token of its own, the further id behind a refusal judged below the version, and one
match of the call's end. The binary hands that function to the worker's activities, so the match
stays where the command's lines stand and is not written twice. Where the command ends at 0 the move
is `accepted`, at 1 `refused` and at 3 of unknown end; so it is at 1 where, behind a replayed
refusal, the version or the further id's outcome was not read. A move of unknown end reports nothing: the
engine ends its one attempt at 15 seconds, the call's own bound, and the record names it again, so
no wait of the runtime's own paces a repeat. The driver sends no query for a refused move and no
second move while one is unsettled; it settles as the record's entry says.

A laying is one activity, tried with no count of attempts, 1 to 30 seconds apart, with the
heartbeat of the runtime's other writes. Its input carries the text, so a try under another build
lays the same bytes. A file that stands with those bytes counts as laid, which a turn that starts a
laying twice relies on; other bytes end it for good. The two files take the modes that the worker's
umask leaves: the lead's entry keeps no limits' file whose bits it could lend. An ask that is still
tried as its lead retires is cancelled, and the retirement is laid once the ask has ended, so no
ask appears behind it in one run. The layings of one lead, also those of two runs, take turns under a
lock of its directory, and no ask is laid where `retire.md` stands: a lead's directory that
holds `retire.md` is a retired lead's, whatever else stands in it or comes to stand in it.

At most 1,000 items run at once, half of the 2,000 pending activities past which the pinned server
fails a workflow task at every try, and at most 500 of them are layings, since a laying that is tried
again and again keeps its place; the record names the others again at each end. One task begins at
most 1 MiB of their names and paths as JSON, moves ahead of layings, since the server takes no message above
4 MiB and ends a run whose completion it refuses for its size; the next task begins more. A run's first
task reads the record at its own time, with its events, ahead of any start, so a carried move whose
limits or whose duty has gone since the turn is not sent.

One timer stands. The record's due moment moves with each duty that comes and goes, so a timer that
is due no later than the one named goes on, and only a later one is cancelled for it: a wake
decides nothing, and the task behind it starts the one then named. Such a wake is also the task in
which a duty past its request's deadline leaves the record, with no signal. An update that ends with
a reply does not wait for its last tell, and the pinned server's source drops a signal that it has not
delivered when its sender's run ends (`processSignalExecution`, v1.32.4), so the allocation can count
an ended duty until that task.

Behind a worker's restart the engine keeps what was started, and the replay starts nothing again.
Behind a turn the new run's first task starts what the carried record names.

**Across builds:** the driver's first start of a run stands under a patch, `allocation-driver` with
the history's length at that task behind it, as the turn's does. A run that a build with no driver
wrote is so taken up at its first task under this build that names something open, and not at its
next turn, which a quiet factory may not reach for months: its moves and asks would stand open with
no sign of why. The earlier build's tasks answer no on a replay. Without a patch the library does
not fail such a replay; it holds the commands of those tasks back and sends them in the task at hand,
a move that has settled since among them, also one of a key whose limits were taken away. The way
back is a declared break: a build with no driver fails the tasks of a run in which this one started
something, until a build with it serves the run again. The carried form stays at version 0.
The record checks one pair of a tell's summary, its state against its work state, ahead of dropping a duty: a
tell whose pair disagrees is passed over and fails no task. "A duty tells the allocation where its request says
so, and the allocation's history turns with its record whole" has no field checked against another; this is an
exception, as a build at another commit can send a tell. It tells contradictory fields apart, not who sent them.
The carried record's reader has no such check, since each build keeps a tell's summary only with a work state.

`answer --lead <k> --as <name>` sends the adapter's answer as a signal, `answer`, and ends at 0 once
the server took it. It refuses a name that no transfer takes ahead of any connection, so no name of
unbounded length comes to the record by the command; the record's own bound on a refused name that
reaches it by another road is a later change.

**Reason:** D2, D4 and D6 of the specification of scaling (issue #73) with points 14, 17, 19, 20 and
27 of its comments, and issue #111. Every wait and retry is the engine's; delivery completes
nothing; and a retirement stands behind the install of each duty that a landed move took off the
lead and that still names the move's target, because the move settles on the summary that reads
`held`, and never on the transfer's own end. A moved duty that closes, that the record drops, or that
its own deadline has handed on above the move's version holds no retirement (point 13): until that
handoff's install returns the target of that duty's update admits the retired lead's version, while
its name holds none that stands and its answer counts for nothing.

**What would change it:** a caller of the command's match outside the binary, which moves it into
the library; an adapter that runs as another user than one whom the umask admits; or a time for an
ask that nobody answers (point 29), which adds a moment to the timer.
