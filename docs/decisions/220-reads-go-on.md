## 2026-12-25: A read that states no finding is made again until the request's deadline, under a patch of the task's own name

**Decision:** the count alone ends the update on no read of the verifier that
states no finding. Behind the third read under a version, and behind each later
one, whatever its end's word, the next is due 4 seconds behind that end, and
twice as long at each further place, 8, 16 and on. The waits behind the first
two, the three attempts of an install and of an application, and what a read
that states a finding does stay as they were. The request's deadline is read
ahead of the wait and ends the update there; a transfer, the handoff, a close or
a fixed result drops it. The record tells the wait by its entries alone, as the
timer `attempt`, and gains no member.

This changes five entries on that one point. "The record names the wait between
two attempts of one kind on the target" (2026-12-21) ends a stage once its reads
are spent. "A record that holds a retry or waits for one reads in by the wait's
due moment" (2026-12-22) gives the due moments of three reads; the read-in now
holds a fourth and each later one to its own, and a set whose update an earlier
build closed at its third read reads in as it closed. "A wait between two
attempts is no safe pause" (2026-12-22) says that an export is refused for 1 or 2
seconds; behind a third read the refusal lasts as long as the wait. "A statement
of absent stands on the verifier's read of the side an applier writes"
(2026-12-22) has the update fail with `unread` once its reads are spent; it now
fails so at the request's deadline. And an open update beside another's entry at
its result's path, whose reads start no command by "A stage looks at the result's
path at its entry and ahead of each further making, and starts no command once an
entry stands there" (2026-12-24), makes those attempts
up to the deadline as well, and fails there.

The record's step takes the rule as an input, `goes_on`, which decides at the end
of a third read or a later one alone. The driver takes the step by both answers,
and only where the two records differ asks the engine's library for the patch
`reads-go-on-<n>`, `<n>` the history's length at the task. A history written
ahead of the rule holds no such marker and replays by the rule that wrote it. A
history that holds one does not replay under an earlier build, a declared break
of replay.

**Reason:** the three reads end inside some 3 seconds, so a verifier that could
not read the target for a few seconds left a change that stood as `failed` and
`unread` with most of the request's deadline unspent, and its reader sent a
further request, which applied the change a second time (issue 195). The deadline
is the bound that the caller chose. Doubling keeps the reads few: at most 32
behind one application inside the longest deadline that a request may name. One
patch for a whole run would take a history whose earlier task ended by the count
for one of the new rule; a name for each task leaves each to the build that wrote
it.

**What would change it:** a target whose verifier costs too much to run at these
moments; a history that the markers bring near the engine's bounds; or a promise
of replay across builds, under which the patch is retired by the library's own
steps.
