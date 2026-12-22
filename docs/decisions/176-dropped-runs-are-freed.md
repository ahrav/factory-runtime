## 2026-12-22: A run that the worker drops is freed, by a token of its own for its activities

**Decision:** each activity of an update takes, as its cancellation token, one
child of the run's own token, which the workflow's code makes at its start and
alone holds. The worker keeps no run between tasks (the entry "The worker keeps
no run of a workflow between tasks"), so each task builds the run from its
input and drops it, and with the child the dropped run is freed whole, its
input with it. A cancel request of the update reaches the child from the run's
token, and so every activity as before, in the same order.

**Reason:** the pinned SDK keeps, at the token an activity takes, a callback
that holds the run's context until the workflow reads the activity's end, or
until the token is cancelled or freed, and without a token named an activity
takes the run's own, which that context holds. So a run dropped
with an activity open held itself: the worker kept one copy of the update's
request for each such task, never given back (issue 176). A token with no
parent, as the timers take, frees the run as well, but no cancel request would
reach an activity. A child held beside each activity's wait would go where the
record stops waiting for an activity it left to run, and a later cancel request
would then not reach that activity, which it does in the histories of earlier
builds.

**What would change it:** an SDK whose callback at a token does not hold the
run's context, or that lets go of a run's callbacks where it drops the run; the
activities then need no token named here.
