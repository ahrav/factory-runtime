## 2026-12-23: Each workflow task of an update is replayed at its own time, by the core's own feature

**Decision:** the package names `temporalio-sdk-core` as a direct dependency, at the exact version
that `Cargo.lock` holds for the SDK (`=0.13.0`), for its one feature
`disable_workflow_task_chunking`. No line of `src/` changes, and no command is added to a task that
leaves none. The core records the rule at a run's first completed task, and each later replay of
that run follows the record, so the rule holds for each update that begins under this build. An
update that began under an earlier build keeps that build's rule for its life and can still stop;
one that has stopped stays stopped; and one that began under this build keeps its rule under an
earlier build of the same library, which undoes no other difference between two builds: the one
course that was crossed so completed under this change's own base. So it lifts the rule for no pair
of builds that every open update ends under the build that started it. `docs/UPGRADING.md` states
what an installation does about it, and the README's "Operating a worker" how a stopped update
shows. The operator's act for a stopped update is the engine's termination. No way to carry one on
is promised: the runtime has no command for the engine's reset, and the project promises no outcome
of one.

**Reason:** the worker keeps no run between tasks (the entry "The worker keeps no run of a workflow
between tasks"), which rests on each task being judged at its own time. The core's default does not
keep that: on the pass that first runs a task it can take the completed task ahead of it, where
that one left no command, as one with it at the later time, and on later passes apart. The record
then ruled on one answer at two times and gave other commands than the history held, and each later
task of the update failed; or no task failed, and an answer's entry changed, a counted one's
verdict among them (issue 236). The feature is the library's own statement of the rule the record
needs. Weighed against it: a command of the runtime's own, such as a marker, in each task that
would leave none. An earlier build has no such command at its place, so it fails the way back;
it costs each such task events; and it leaves the same two builds to keep apart, since a history
written ahead of it holds none. The price of the feature: a direct dependency that no code names
and whose exact version is set again by hand at each upgrade of the SDK, and a mode that the core's
changelog offers for new workflows only.

**What would change it:** an upgrade of the SDK at which the feature goes, becomes the default or
changes its meaning. The cases of `tests/stack/joined_tasks.rs` tell the last, and Cargo refuses a
feature that is gone.
