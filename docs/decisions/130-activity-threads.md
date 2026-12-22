## 2026-12-21: Each activity on a thread of its own, and no command behind its attempt's allowance

**Decision:** the worker runs each plain `fn` activity's work on a thread
that it starts for that work alone (`std::thread::Builder::spawn`), in the
runtime's context of its hand-over, in place of the runtime's pool for
blocking work. The SDK's `#[activities]` macro hands that work to
`tokio::task::spawn_blocking` by a path that names no crate, so a module
`tokio` of `src/workflow/activities.rs` takes it for every activity of the
block there, `resolve`, `assign`, `install`, `apply`, `verify` and `reply`,
and any later one in it, with no change of their signatures; a block in
another module would need that module in scope. A start that the host refuses
returns its error with nothing queued, and the activity fails with it: an
install, an application or a read of the verifier ends `failed`, one of the
attempts that the update counts by the entry "The update counts its
attempts, reads before it retries or replies, and closes behind a fence",
and a resolution, a laying or a reply takes the engine's next attempt. A
panic of the work fails the activity with its message. Every command starts
behind one check of
the attempt's allowance, its deadline less its start as the engine stamped
both, counted on the worker's monotonic clock from the work's hand-over to its
thread; an attempt past it fails there, with nothing made, and a worker's wall
clock that differs from the engine's moves that moment neither way. The
worker's activity slots bound the threads, the SDK's default of 100: an
attempt that the engine ended keeps its slot until its work returns.

**Reason:** the pool queues the work ahead of its thread's start, and a start
that finds no thread alive and can start none panics with the work left in the
queue, so an applier ran behind the failure that the engine recorded, and
behind the update's end (issue 130). A flag that the activity's future clears
when dropped keeps the queue and its delay, and holds only where every
activity carries the flag; a thread of its own leaves nothing to clear. A
thread's start adds microseconds to an activity's hand-over, far under the
reference workload's update; many activities at once, and a host near its
limit of threads, were not measured.

**What would change it:** an SDK whose macro names the crate `tokio` by an
absolute path or offers its own spawner (the module's function then goes
unused, and the lint of dead code fails the checks), a worker that runs more
activities at once than its host gives it threads, or a comparison of
`./bench.sh` that reads the head slower in latency or in the worker's CPU per
completion, traced to the threads' starts.
