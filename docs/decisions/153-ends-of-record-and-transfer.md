## 2026-12-22: What `record` and `transfer` say of an update that the engine ended or the server does not hold

**Decision:** `record` asks the engine once how the update stands, behind
its query and whatever the query gave, within a bound of 15 seconds of its
own. Behind a record it wrote it ends at 0 where the update is open or
ended by its reply, at 1 where the engine ended it with no reply (terminated,
cancelled, timed out, or its reply's attempts failed), with when and that
nothing the record names open is waited for, and at 3 where the engine gave
no word. With no record it ends at 1 where the update refused the read or the
namespace holds no update of the id, and at 3 where none came in the bound,
saying that a running worker returns the record, of an ended update as well,
and that the engine ended the update where it did. `--out -` writes the
record to standard output and to no file, with the same lines and statuses.
A read-out above the cap of 1,048,576 encoded bytes is refused by its size
whichever worker returned it. `transfer` asks for the namespace as the other
commands do; where its call finds no open update of the id it asks the
engine once and says whether the update ended by its reply, the engine ended
it, or the namespace holds none of the id, at status 1; the server's failed
precondition at its bound of updates of one execution, told by the message
that the pinned server gives there, is a refusal at status 1 with the
server's message and no word of a repeat, and its other failed preconditions
of an update, of a paused execution or of a workflow task that failed three
times, end at 3, since a repeat can cure them; at status 3 its line tells the
server's rate limit from an address
that does not answer, and a call with no outcome in 15 seconds from a
refusal. Part 6 of the contract's document states both commands with their
forms, statuses and streams, and part 7 keeps the record's read-out alone
outside the contract.

**Reason:** issue 153, unit (a), and point 1 and the half of point 3 on
`record` of issue 127. A query of an ended update returns the record as its
last task left it, so before this change an update that the engine ended
read out at status 0 with its stages open, and a transfer behind the bound of
updates read as no outcome and sent its caller to repeat what no repeat
cures. The engine's question follows the query's answer: an ended update
stays ended, so a word of an open update asked behind the query holds for the
record it returned, where a word asked beside the query can come ahead of an
end that the record already shows. Status 3 stands wherever no record came or the engine gave no word,
also over an ended update, since asking again settles both; the earlier
worked form ended both at 1 and is not followed there. The code at the bound
was read once on the local stack with the server's bound lowered in a
scratch copy of `stack/dynamic.yaml`: a failed precondition, which no repeat
cures, so its arm ends at 1. The same code stands for a paused execution and
for a workflow task that failed three times (the pinned server's
`service/history/api/updateworkflow/api.go`), which a repeat cures, so the
arm is the code with the bound's message.

**What would change it:** a pinned server that gives another code at its
bound of updates, one whose cure is a repeat, or an engine whose query of an
ended update needs no worker.
