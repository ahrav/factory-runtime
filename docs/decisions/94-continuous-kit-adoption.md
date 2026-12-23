## 2026-12-23: Continuous kit adoption alongside the release evidence in issue 94

**Decision:** extend the roadmap in "The first increment and what waits
behind it" with continuous kit adoption alongside the existing M8 release
evidence in issue 94. The existing adoption requirements still apply. This
work adds a local deployment workflow. It makes no claim about live adoption.

A campaign chooses its contract, required checks and trusted reader once.
A publisher provides one complete tree per supported build. A subscriber
finishes the selection in progress and then takes the latest compatible
generation. Its workflow uses Temporal on a separate queue. A failed
exercise restores the prior selection and pauses new calls. The adapter
reads back ordinary use separately. Each running job keeps its original pin.

**Reason:** replaying a sequence of edits against a changing campaign can
invalidate successive attempts. The release boundary lets the factory check
the assembled program once, preserve campaign state and verify each
subscriber's actual behavior. An independent use record distinguishes
a successful exercise from a job that loaded the changed program.

**What would change it:** a campaign that needs an ordered state migration
or a handoff of a resident service needs its own tested adapter before it
can adopt that kind of change. Measurements that show the shared store or
queue misses the deployment budget would require revisiting that boundary.
