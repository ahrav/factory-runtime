## 2026-12-22: `updates` reads the open updates of a namespace from the engine's own record

**Decision:** one command of the binary, `updates [--prefix <text>]`, tells
which updates of a namespace are open, since when, what the engine has
pending for each and when a worker last polled. It makes three kinds of call
(a page of the engine's list, a description of each listed run by its run id,
and a description of the task queue), sends no query, and writes nothing but
its lines. Each call has a bound of 15 seconds of its own, and four
descriptions are in flight at once. An item of an activity carries its moment
as a task does. A call with no answer in its bound, or refused for its rate,
ends the command at 3 with no last line; any other failed call ends it at 1.

**Reason:** an operator asks these questions while no worker serves, holds the
binary and no source tree, and `record` needs a worker. The engine's record
holds the answers, so no update pays events, bytes or a marker for replay: a
line of each update's memo was weighed and set aside for that cost. The run id
keeps a line to the run that was listed. The activity's moment answers "since
when" for the runtime's own work. `--prefix` helps where the engine is slow or
throttles, and not where it refuses or breaks off a call, so those two ends
have statuses of their own.

**What would change it:** a release of the duty contract that states the
command, or a namespace whose open updates are too many for one description
each.
