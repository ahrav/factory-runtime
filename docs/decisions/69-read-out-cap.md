## 2026-12-21: A read-out's answer is capped at 1,048,576 encoded bytes

**Decision:** this entry changes "The record's read-out at version 0, and the
verifier's two items". It keeps the read-out's form and only narrows what the
query gives: the handler refuses a read-out whose answer, the record as one
JSON string, holds more than 1,048,576 bytes, as the query's own failure with
both figures, and `record` then ends at status 1 and writes nothing.

**Reason:** the pinned server takes no message above 4 MiB and ends an update
whose task's completion it refuses for its size (issue 69). The answer to a
query that meets an open task travels in that completion, with at most two
commands that carry the request's file, each smaller than the read-out, which
holds that file, and with no second answer, since the server buffers one
query for an update: three parts of at most 1 MiB, and 1 MiB for the framing
and for the messages of the transfers that task takes.
A refusal still adds some 124 bytes, which end an update whose own commands
and transfers leave less room; a larger request ends on its own commands with
no read.
Measured on that stack at its defaults, by two bisections of 15 sizes, one run
a size, on a first task with the owner's answer waiting, an id of 13 bytes and
names of 3: with one refused read the update completed up to a carried form of
2,096,668 bytes and was terminated from 2,096,669; with no read, up to
2,096,730 and from 2,096,731. A longer id, holder's name or worker identity
takes from that room, so these sizes are no bound on a request; that bound is
another change.

**What would change it:** another message limit, a second buffered query, a
third command of the request's size in one task, messages of the transfers
one task takes that fill the 1 MiB left beside the three parts, or a read-out
in parts.
