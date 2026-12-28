## 2026-12-27: A hold on a merge has a reason and an end

**Decision:** sessions settle a hold between themselves by the rules below. The owner decides none of them.

**A hold on a merge**

- **A fault is an open review thread** on the pull request, with the file, the case and what goes wrong. The
  merge queue lands no pull request with an open thread. The thread is resolved by a fix, or by evidence that the
  case cannot happen.
- **Time to read is a hold in the merge queue**, set by the queue's keeper with a reason and an end at most two
  hours ahead. It is set once for a pull request. A fault found in that time becomes a thread.
- **A letter alone holds nothing.** Its receiver answers with these two ways and goes on.
- **A dispute goes to a reviewer who wrote none of the code.** The reviewer runs the case. If it fails, the thread
  stays open until it is fixed. If it passes, the author resolves the thread with that output.

**A program that acts by itself on the live channel**

- Its merge turns nothing on. It lands like every other change, behind an independent review with no blocker left
  and a rehearsal on made hosts at the head that lands.
- The session that keeps the live channel ships it and turns it on. It does so when the build stands on the first
  host, the rehearsal passed on that build, and the way to turn it off was tried on made hosts.
- A [direct release](493-a-direct-release.md) of a communication component has no first host. The same session ships it and turns it on by
  `activate`. It does so when [the two-role check](493-the-two-role-check.md) passed the exact manifest and the activation, the rehearsal
  passed on that build, and the way back was tried on made hosts, behind a first write of its state too.
- When one of these conditions fails, the program stays off, and an issue names the failure and the session that cures it.
- The author opens an issue with the label `live-step` when the build is ready. The issue closes when the program is
  on. A timer reads these issues. One that is open for four hours goes by letter to the queue's keepers, and the
  second keeper assigns the step to a session that is at work. A draft that stood still for four hours goes too.

**Reason:** a letter held a merge with no fault and no end, and the work waited for a person. A thread and a hold in
the queue are both read by the program that merges, and a hold in the queue ends by its own time.

**What would change it:** a fault that landed because a time to read had ended. The two hours then grow.
