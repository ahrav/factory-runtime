## 2026-12-22: `request` takes a result as its run's by its own update's completed reply alone

**Decision:** where the wait of `request` ends with no end of the update seen and
a result of the request's `id` stands at its path, `request` reads its own
update's history once, by the namespace and the run it started, with no worker
and for no longer than its margin of 12 seconds. Where the reply's activity has
completed there, `request` ends at the status that the result states, with one
line more that the engine had not closed the update inside the wait. Else, and
where the read fails or gives no word, it ends at status 3 and does not take the
result as this run's. Behind an end that the engine reads as failed, a
termination among them, it ends at status 3 and takes no result. This changes
one point of the entry "An update rides out refused writes: two kinds of
activity, one rule each, and an end of `request`" (`71-refused-writes.md`),
under which a wait that saw no end ended at status 3 whatever stood; its wait
stands. The hold of a result's path (`77-hold-a-results-path.md`) and the
heartbeat of a reply (`183-heartbeat-for-a-laying-and-a-reply.md`) stand as
landed.

**Reason:** the reply's activity returns success only once it published the
result or settled one equal to its own; at an unequal result it ends at once
with an error. So a completed reply in the update's own history proves that the
file states this run's outcome. A file of the `id` alone does not: the same
request file under another namespace starts a second update of the same `id` and
path, whose result `request` took as its own behind a failed end. And an engine
that closes the update behind the wait, as where a worker is killed on its last
task, left status 3 beside the run's own result.

It does not decide how the engine then ends the update: one terminated behind
its result and behind the wait was reported by its result's status. A longer
margin was not taken, since it delays each `request` with no end to see and can
miss a further lost task; nor was a read inside the wait, or where no result
stands.

**What would change it:** a reply that completes over another update's result, a
result that names the update that wrote it, or a history too long to read inside
the margin as a common case.
