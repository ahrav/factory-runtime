## 2026-12-24: A laying that the record stops naming is cancelled, and the next version's begins behind its end

**Decision:** where the record stops naming a laying that is open, the workflow
cancels it and waits for its end, and it starts no other laying of the update
ahead of that end. The cancel takes the kind of the pinned SDK that reports the
end only once the engine has it: a try that waits is never made and ends at
once, and an attempt in flight, which watches for no cancel, runs on and ends by
its own report. That end changes nothing in the record, which gains no field and
no word. An install, an application, a read and each timer stay as they were.

A laying that the update's first task starts and one of its messages stops
naming is cancelled by the next task. A cancel in the task that starts it would
take the start back, and part 4 of the contract has that task lay the owner's
instruction also where it reads an answer that counts.

A cancel request of the update still ends a laying at once, in flight or not:
the workflow reads the request itself there, since the kind above would hold the
update open until the attempt's report.

This changes three earlier entries. Of "What a laid file tells its holder, and
the notice a former holder is left" (issue 156) the last thing that would change
it has come: a laying that runs on behind a move put a command back behind the
notice's look; the rest of the entry stands. Of "A run that the worker drops is
freed, by a token of its own for its activities" (issue 176) a laying takes a
child of the token that every other activity takes. Of "The kept line of the
replay walk is how a pull request declares a break of replay" (issue 224) a
line's commands now carry the cancel of a laying; that of a timer still passes.

It is a declared break of replay, of the kind `command`, for a history in which
an answer that counted, a transfer, the handoff, the request's deadline or a
read that ended the update came over an open laying. No path reads the earlier
form (`docs/UPGRADING.md`). The walk's model of the driver changed with it, and
one walk plays both builds in `tests/replay_walk/two_builds.sh`, so the script
finds the two builds equal; the kind was read by each build's own walk.

Two limits stay. An attempt that the engine ended by itself while the worker
still ran it, at its 60 seconds, at the deadline that bounds its laying or past a
missed heartbeat, can write behind the next laying. And a former holder keeps
the instruction that the attempt in flight laid where no laying follows it, as
where the next holder's answer counts while its own laying waits: the record
refuses its answer.

**Reason:** the two layings are ordered nowhere but in the workflow. A cure
inside the laying's activity would take a lock for all layings of one id and a
walk of other holders' directories, and would still write an instruction where
its look misses. The price is a wait: the next holder's instruction can stand
behind a slow attempt of the former one, for 60 seconds at most, while each
deadline comes on time.

**What would change it:** a laying that watches for its cancel ahead of its
publication, which would shorten the wait and close the first limit; or a next
laying that is shown to wait behind a slow attempt often enough to cost a holder
its turn.
