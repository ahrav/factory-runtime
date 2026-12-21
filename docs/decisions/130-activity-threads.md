## 2026-12-21: Each activity on a thread of its own, and no command behind its attempt's deadline

**Decision:** the worker runs each plain `fn` activity's work on a thread
that it starts for that work alone (`std::thread::Builder::spawn`), in place
of the runtime's pool for blocking work. The SDK's `#[activities]` macro hands
that work to `tokio::task::spawn_blocking` by a path that names no crate, so a
module `tokio` of `src/workflow/activities.rs` takes it for every activity of
the block, `resolve`, `assign`, `install`, `apply`, `verify` and `reply`, and
for any later one, with no change of their signatures. A start that the host
refuses returns its error with nothing queued, and the activity fails with it
under its stage's retry rule; `apply` keeps its one attempt. Every command
starts behind a comparison of the attempt's deadline, as the activity's
context gives it, with the clock, and an attempt that begins behind it fails
there, with nothing made. The threads are bounded by the worker's activity
slots, the SDK's default of 100, plus the threads of attempts that the engine
ended while their work runs on, each bounded by its command's 60 seconds and
the syncs behind it, which have no bound of their own; the pool bounded them
at 512 and kept a thread idle for 10 seconds for the next activity.

**Reason:** the pool queues the work ahead of its thread's start, and a start
that finds no thread alive and can start none panics with the work left in the
queue, so an applier ran behind the failure that the engine recorded, and
behind the update's end (issue 130). A flag that the activity's future clears
when dropped keeps the queue and its delay, and holds only where every
activity carries the flag; a thread of its own leaves nothing to clear. A
thread's start costs microseconds against an update of seconds, as the pull
request measured.

**What would change it:** an SDK whose macro names the crate `tokio` by an
absolute path or offers its own spawner (the module's function then goes
unused, and the lint of dead code fails the checks), a worker that runs more
activities at once than its host gives it threads, or a measured cost of the
thread's start inside an update's budget.
