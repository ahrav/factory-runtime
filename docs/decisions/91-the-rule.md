## 2026-12-21: The rule is one pure function of a key's inputs, and spare reads the second condition the specification settles

**Decision:** the rule of the allocation stands in `src/allocation/rule.rs` as one function,
`rule(limit, leads, duties, moves, kept, others, at)`, evaluated for one key (a scope and a
responsibility): the key's limit where the factory supplied one, its leads on record, its open
duties' summaries, its unsettled moves, what the record kept of the last evaluation of the key
(the spare moment, the `leads_at_most` last used and the marks of a lowered bound), the names the
other keys' open duties and unsettled moves hold, and the task's time. It returns the transfers,
one ask and the retirements, and beside them spare, the leaving leads, `waiting`, the bound it
used and the marks, for the record to keep. It reads no clock, file or engine and takes no order
from how its inputs are listed. A lead is either named by the factory, with the moment the record
first read it, or asked for under a number, with the name its answer gave once it answered. It
holds D4 to D7 of the specification of scaling with the corrections its issue's comments state:
each duty counted once, a move toward its target and off its source only while the summary names
the source at the version the move expects, the room of the serving leads ahead in D5's fit,
`waiting` as the independent duties that found no serving target, no successor tried last, a lead
that joins past the bound read as demand and a lowering marking the last asked leads above it, the
newest of a lead's duties by `accepted_at` then id, and the gate reading the other keys' names.
Beside them stands point 23 of the specification's comments on a target's room: as a move's
target a lead's room still counts a duty that a move takes off it, until its summary names another
holder, and the ask credits that place as it credits the room of an asked lead that has not
answered. Beside them stand points 27 and 28: the caller gives every lead a move names, since a
lead the factory named stands while an open duty of its key names it or an unsettled move of its
key names it as its target; and toward a lowered `leads_at_most` such a lead counts only where it
holds an open duty that no unsettled move takes off it, for the making of a mark and for its
clearing alike, while the ask's budget counts every lead of the key. D5's second condition of
spare is the one point 26 of the specification's comments settles: a lead ahead of the last
asked one passes where its full count by D4 is at most `held_at_most`, or where every duty
counted there is `held` with `may_move` false and no unsettled move. The caller gives the key's
leads that are not retired. No production path calls the rule yet.

**Reason:** D4 has the rule work inside one key, and the specification's correction 8 gives it the
other keys' names as one more input, the one thing of another key the gate needs; a rule per key
is checked over every order of a small world by a checker written from the ticket and not from the
rule. The second condition as the proposal of the specification's point 11 worded it lets an empty
asked lead retire beside an independent duty that still needs it, and the next task asks again
with no outside event, which P9 rejects; the condition point 26 settles holds both of the worlds
point 11 names.

**What would change it:** a later correction of D4 or D5 in the specification, which changes the
lines of the rule and of its checker that state the corrected sentence; or a record (U4) that
needs the rule over a namespace at once rather than a key at a time.
