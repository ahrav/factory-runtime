## 2026-12-23: Continuous kit adoption alongside the release evidence in issue 94

**Decision:** extend the roadmap in "The first increment and what waits
behind it" with continuous kit adoption alongside the existing M8 release
evidence in issue 94. The existing adoption requirements still apply. This
work adds a local deployment workflow. It makes no claim about live adoption.

A campaign chooses its contract, required checks and trusted reader once.
A publisher provides one complete tree per supported build. A subscriber
finishes the selection in progress and then takes the latest compatible
generation. Its workflow uses Temporal on a separate queue. The adapter
reads back ordinary use separately. Each running job keeps its original pin.

New jobs take the last release that passed its exercise. A release that fails,
that a campaign's policy refuses or that is ten minutes late is reported and
stops no job. Jobs stop only where no release that passed fits the policy. A
release that keeps failing is tried again at growing waits, up to 8 minutes.

**Reason:** replaying a sequence of edits against a changing campaign can
invalidate successive attempts. The release boundary lets the factory check
the assembled program once, preserve campaign state and verify each
subscriber's actual behavior. An independent use record distinguishes
a successful exercise from a job that loaded the changed program.
Stopping new jobs on a failed or late release was weighed and set aside: one
bad release, or one outage of the worker, would then stop every subscriber of
the kit at once, though each still holds a release that passed.

**What would change it:** a campaign that needs an ordered state migration
or a handoff of a resident service needs its own tested adapter before it
can adopt that kind of change. Measurements that show the shared store or
queue misses the deployment budget would require revisiting that boundary.

## 2026-12-24. Keep each store's work on its own queue

A store may share a namespace with other stores. Its stable name identifies
the queue and scopes the workflow ID. A common queue lets a worker without
the release take the task. A common workflow ID lets a notification wake
another store's subscription. The default route keeps both identifiers for
existing histories. Local installation and the update workflow do not depend
on the name.
