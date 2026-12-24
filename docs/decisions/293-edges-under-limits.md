## 2026-12-24: A runtime that does not start, a stop with no thread and a write past a limit of a file's size end at a status the contract names

**Decision:** three edges of the binary under a host's limits take statuses
that part 6 of the contract already has, and no new one.

A command whose runtime does not start ends by one line at the status
that it has where no connection to the server was made: 3 for `request`,
`transfer`, `record` and `allocate`, and 1 for every other command that
connects, the three of `kit` among them. One function of `src/main.rs`
gives that status, and the case of `tests/command.rs` holds each form
to one status with no runtime and with no server, so a change of the one
status is a change of both. The call for help and a misuse are answered
ahead of the runtime. Where the runtime's builder panics, a hook ends the
process there, by `std::process::exit` at that status behind the one line.
The hook stands for that one call and the earlier one is put back behind
it. It is the process's: a panic of any thread inside the call ends the
command so, and the threads that live then are the runtime's own workers,
with no task yet. The line carries the panic's message, the one source of
the cause, with the system's reason where the host refused a thread, and
leaves out the place that a panic's text names. The exit runs no destructor
and joins no worker thread that did start. No command holds a lock, a child,
a hold or an open file at that call: the commands' work is a future that
has not run, `kit worker` and `kit notify` have checked their arguments,
and `kit deliver` has returned from its distribution, which let its lock go.

A worker stopped where its host refuses it a thread ends at 0. A run of the
library that serves workflow tasks asks the runtime's pool for one thread in
the last step of its stop, behind the end of that run's own polls and tasks,
and panics where it gets none. In `kit worker` one run serves workflow tasks
and activities, so there the thread is asked for behind the activities' end.
In the update's worker each room is such a run and the activities have a run
of their own, which asks for no thread: a room can be refused its thread
while a command still runs, the line is said then, and the process ends
behind that command's report, at 0. The worker catches that panic, told by
tokio's own words for it, around each run of a worker of the library, says it
once and in one line, and leaves its text out. Any other panic of a room's
run or of the activities' fails that run, at status 1, with the other runs
drained. One of the allocation's run is taken as a failed run of the
allocation's worker is, by `both`: the worker says that it serves the
allocation no longer, its duties go on, and its status is theirs; ahead of
this change such a panic left the worker's run and ended the process at
status 101.

The binary holds a handler of SIGXFSZ that does nothing, from the first
statement of `main`, set by one declared call of the C library's `signal` in
`src/lines.rs`. A write past the limit of a file's size returns its error
and takes the course of every refused write. A command that the worker
starts has the signal at its default.

This adds to the entries "SIGHUP stops the worker, a command's group
ends with its leader, and what the stop relies on" (the worker's stop),
"The runner signals the group behind a failed look, a refused signal is no
pass, and the stop's texts say what the code gives" (a command's signals),
"Each activity on a thread of its own, and no command behind its attempt's
allowance" (the pool's panic, and an activity's caught one) and "An update
rides out refused writes: two kinds of activity, one rule each, and an end of
`request`", which stay as written.

**Reason:** each of the three ended the process at 101 or by a signal, so a
script read no status of the contract, and a worker that ended at its stop
lost the report of the applier it ran. A caught unwind around the runtime's
start, as around an activity's work, was tried and does not hold where the
host refuses a thread behind one that did start: the unwind drops the pool,
which waits with no bound for the threads that run, so the command never
ends. A drain that did not complete must not read as 0, so the worker tells
the one panic that the library can only raise behind its drain from every
other. An ignore of SIGXFSZ is one call as well and passes to each command
that the worker starts, whose write past its own limit would then fail and
leave it running; a caught signal goes back to its default at a program's
start, so the runner sets nothing. The handler is set in an `unsafe` block, as
the start of a kit's program sets SIGPIPE: no dependency of the tree sets a
signal's disposition by a safe call ahead of a runtime, and adding one for this
call was declined.

**What would change it:** a tokio whose builder returns the refusal of a
thread as an error, or whose refusal reads in other words, which the case
of `tests/stack/threads.rs` shows; a library whose stop needs no thread,
or one that asks for a thread ahead of its drain's end; a dependency that
sets a signal's disposition safely; or a command that must inherit an ignore
of SIGXFSZ.
