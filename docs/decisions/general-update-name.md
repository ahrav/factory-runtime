## 2026-12-23: The runtime's core names an update of a target, and the dashboard is the example's alone

**Decision:** the workflow's type is `TargetUpdate` and its task queue
`factory-runtime-target-update`, in the place of `DashboardUpdate` and
`factory-runtime-dashboard-update`. The assignment's and the applier's
instructions say "the update" and "the target". The documents say "one update
of a target" where they state what the runtime does. The word "dashboard"
stays where the target is one: the shipped example with its files and scripts,
the tests and the workload that run on it, the live step, and the records of
what was decided and released before.

This is a declared break of replay in both directions with v0.1.0 and with
each build of `main` ahead of this change: a worker polls the queue of its own
names alone. No path for the earlier names stays in the code. Every open
update ends under the build that started it, as `docs/UPGRADING.md` asks of
every move, and the read-outs of closed duties are taken ahead of the move.

The duties' worker no longer registers the allocation's workflow. That
registration, of "The allocation runs on a task queue of its own", served an
allocation that an unreleased build had started on the duties' queue, and no
such run can stand on the queue of the new name. That entry's move by deletion
is now ahead of this change for such a run; the rest of the entry stands.

At this landing `./check.sh` runs its two-build cases with
`FACTORY_RUNTIME_REPLAY_BASE` naming the head itself, since no pair across the
change can replay; from the next landing the base holds the new names and the
cases run on two builds again.

**Reason:** the project's owner asked for the general name. A request names
any target, and the applier and the verifier are the caller's commands; the
engine's names and two instructions said "dashboard" for every one of them.
"Duty" was weighed for the name and set aside, since a duty is the assignment
that a holder has and a transfer moves, and the thing an update changes is its
target. Serving both names was weighed as well: it needs a second workflow
type and pollers for a second queue in every worker, for updates that the rule
of every move already ends ahead of it. The engine's names stand outside the
contract (part 7), and the live step is outstanding.

**What would change it:** an installation that has to carry open updates
across this change.
