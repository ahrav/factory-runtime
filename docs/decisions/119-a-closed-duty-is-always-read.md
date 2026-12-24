## 2026-12-22: A closed duty is read and exported whatever an earlier attempt of it read

**Decision:** a closed duty whose reply has ended stands at a safe pause. It keeps nothing open
and owes nothing on an earlier attempt, so `record::safe_pause` asks `Record::owed`, the writer's
test of an action of unknown end, of open duties alone. `next` prints `none` for such a duty with
how it ended, and `export` writes its set. An open duty is judged as before: an attempt of
unknown end that no later read stated, or an application of unknown end that no later version's
install fences, holds its pause.

**Reason:** the test answers whether a duty that ends over an entry has to close first, and a
closed duty has ended. Asked of one, it refused for good a duty that completed behind an install
of unknown end and a second that returned, where no read stated the change, and it told two duties
of one end apart by whether a read stood ahead of the close. No later moment and no further act
could change either answer, so such a duty could be neither read nor kept as a checkpoint. What the
attempts read stays in the set, in the entries of `actions`. A result that failed at the
application or the verification states the effect that was read of the target, or `unread`; one
that failed at the assignment states none, and the entries alone show how its installs ended. Passing says that the duty asks
no further step of its own, and not that its effect is settled. Weighed and set aside: a line
of `next` that names the attempt of unknown end beside `none`, since nothing is owed on it and the
record holds it.

**What would change it:** an act that a closed duty's reader has to take over an earlier attempt,
which the record would then keep open.

**Beside it, on the export's directory:** one that stands at the export's entry and does not resolve
is refused there, and one that does not stand keeps its path as given for the one comparison with
the duty's own paths and is always refused behind it, so that a destination below `holds` or `runs`
is named as such and no step writes under an unresolved path.
