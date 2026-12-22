## 2026-12-22: The allocation runs as one workflow a namespace, changed by `allocate` and read out by `allocation`

**Decision:** a namespace's allocation is the state of one workflow,
`Allocation` in `src/workflow/allocation.rs`, registered beside the duty's
workflow on the duties' worker and task queue, under one id,
`ALLOCATION_ID`, that holds a `.`, so no request's id equals it. Its state is
the record of `src/allocation/record.rs`: each task that brings a change
applies its changes by `task(record, events, at)` at the task's time, behind
all the task's signals, and nothing else changes the record. A change is a
signal, `change`, whose one JSON payload holds the limits' file's absolute
path and text and the version it expects; a payload that does not read
changes nothing, so no signal fails a task. The workflow takes no update,
starts no activity or timer and never continues as new; its wait takes a
token of its own, so a cancel request ends nothing, and a task with no time
panics, which fails the task and not the run. A query, `allocation`,
returns the record's read-out under the duty's cap on a query's answer.

`allocate --file <f> --expect <n>` reads the file by the request's file
reader (`read_text`, shared with `Request::read`) and the limits' reader
ahead of any call, and ends at 1 with the reader's words on a refusal. A
change that expects 0 goes as a signal with start, under the conflict
policy's default and the reuse policy that refuses an id whose run has
closed, the one `request` sets; any other goes as a signal alone. It then
reads the record once, by the query with the reject condition "not open",
through a handle of the id alone, all inside 15 seconds with the connection.
It ends at 0 with `allocation: version <v>` where the read-out stands at n+1
with the file's limits, compared as the read-out writes both
(`record::read_back`); at 3 with `no outcome in 15s; the same command again
or allocation settles it` where it stands at n or nothing was read, a failed
connection and a paused run among them; and at 1 with `expected version <n>,
the allocation stands at version <v>` otherwise, no allocation read as
version 0, or with `the allocation of this namespace has ended` where the
query is rejected for a closed run. A signal the engine refuses as reaching no
run, or a signal with start it refuses under the reuse policy, leaves the read
to say which; any other failure of a call is no outcome. The ends are one pure
function of the read, the file's limits and `<n>` (`judged` in `src/main.rs`).

`allocation --out <file>` reads the record by the same query inside 15
seconds and writes it as `record` writes a duty's; with no allocation, an
ended one, or no answer it ends at 1 with a line of its own and writes
nothing. No line either command prints names the id, the namespace or a task
queue.

**Reason:** the specification's D2 and D3, and the first step's four runs on
the pinned stack: a signal with start where none stands starts the workflow
with its signal in one step; a second against the standing run is delivered
to that run; a query sent behind a signal's returned call reads that signal's
end; two signals that wait for one task are judged by that task in the order
the history holds them. The reject condition tells an ended run from no run
with no worker, and the reuse policy keeps a first change from starting a new
allocation over a closed run the engine keeps.

**What would change it:** a stop traced to the allocation's tasks on the
duties' worker, which moves it to a task queue and a worker of its own (D2);
a turn of the history, which a later ticket adds; or a caller that needs a
change's end read behind a further accepted change.
