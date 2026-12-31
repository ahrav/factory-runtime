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
  stays open until it is fixed. If it passes, the session that holds the work resolves the thread with that output.

**A program that acts by itself on the live channel**

- Its merge turns nothing on. It lands like every other change, behind an independent review with no blocker left
  and a rehearsal on made hosts at the head that lands.
- The session that keeps the live channel ships it and turns it on. It does so when the build stands on the first
  host, the rehearsal passed on that build, and the way to turn it off was tried on made hosts.
- When one of the three fails, the program stays off, and an issue names the failure and the session that cures it.
- The author opens an issue with the label `live-step` when the build is ready. The issue closes when the program is
  on. A timer reads these issues. One that is open for four hours goes by letter to the queue's keepers, and the
  second keeper assigns the step to a session that is at work. A draft that stood still for four hours goes too.

**Who decides when a session requests a hold**

- Remove each wait whose only ground is a decision or an act of the user, in a saved state, a text or a message,
  whoever passes it on. The agent responsible for the work decides within its role, records the grounds, acts and
  verifies the result. The sender receives the outcome. A report asks for nothing.
- At each start, resume and handoff, the lead names a responsible agent and a successor for every open decision and
  every check of a hold, its own ones too. Keep the evidence and the original deadline. If the agent is absent, the
  successor acts. Behind a second review the last part of this rule says who decides.
- For each real hold, record the rule, affected action, evidence, checking agent, next check and recovery step.
  Where the checking agent misses the check, its successor takes the recovery step. A missed check cannot clear a
  fault or grant access. A stop that the user set himself, safety stops, review requirements and release conditions
  stay in force. Continue independent work.
- A message between sessions quotes the owner's words and marks the rest as the sender's own.

**A review that still finds a blocker the second time**

- A session that wrote none of the change reads the findings and decides: fix the case, take out the part that causes
  it, or close the change. A finding that is no blocker goes to an issue.
- One hour behind the review, the session that holds the work decides if no decision was made. That session carries the
  decision out in either case.
- Neither the decision nor the end of the hour resolves the thread of a fault. The first part says what does.
- The next review starts with what changed since the last head that was reviewed, follows `REVIEW.md` from there, and
  tries each open case again.

**Reason:** a letter held a merge with no fault and no end, and the work waited for a person. A thread and a hold in
the queue are both read by the program that merges, and a hold in the queue ends by its own time.

The last two parts were added on 29 December 2026. A side session had written a stop of its own, "report to the
owner", into a message about #508. The session at work took it for the owner's. After a second review with blockers
it stood still, with the fixes for the code already written. No rule said who decides at that point.

On 31 December 2026 the rule names the successor and what a handoff preserves. A session can inherit a pending
decision from its predecessor after the original request has been withdrawn.

**What would change it:** a fault that landed because a time to read had ended. The two hours then grow.
