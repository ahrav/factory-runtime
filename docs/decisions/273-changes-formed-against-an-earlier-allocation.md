## 2026-12-24: A change formed against an earlier allocation is discarded, whatever its end

**Decision:** where an allocation's run is deleted, or an ended allocation's retention ends, every
change formed against the earlier allocation is discarded, whatever its end, and its callers stay
stopped until the new allocation's first change stands at version 1. This widens what "The
allocation runs on a task queue of its own, and its two commands name the cause of no outcome"
says of "each `allocate` that ended at 3 and waits to be sent again".

**Reason:** the new allocation counts its versions from 1 again, so a change's `--expect` can match
whatever end the change had, and a change that expects 0 starts an allocation where none stands.

**What would change it:** a run on the stack that shows one of those changes refused.
