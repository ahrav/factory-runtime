## 2026-12-21: The recovery's kill waits for the owner's answers that are due

**Decision:** in the recovery scenario the settle ahead of the kill passes an
update whose instruction is laid with no answer sent only once every answer
it is owed, whose instruction has appeared, is due by the scripted owner's own
rule: its instruction standing the owner's delay behind its appearance. The
owner's pass and the settle read that rule from one function, so the owner
answers every update open at the kill in its first pass behind it, and the
kill falls up to the owner's delay behind the arrival window's end. Behind the
run, a recovery in which an answer owed to an update open at the kill came due
behind the kill, as an instruction a handoff lays behind the settle's reading
does, is invalid. The time to the last result keeps its definition, from the
kill to the last result of the updates open at it. Since the change alters a
definition that `docs/PERFORMANCE.md` states, the workload's identifier
changes from `dashboard-update-1` to `dashboard-update-2`, and the harness
refuses a comparison of an arm at the earlier harness with one at this one.
This changes the recovery's hold as the first definitions of the benchmark
stated it.

**Reason:** the settle passed such an update at once, so the kill fell inside
the owner's delay of the youngest open updates; their answers went up to that
delay behind the kill and stood in the time to the last result. A slower
update moved the kill later by as much as it moved the last result, so the
figure did not move with it (issue 136). Counting each open update's result
from its own answer instead would change what the figure means. An arm at the
earlier harness kills ahead of the due answers, so a comparison across the
change would read the harness's change as the head's.

**What would change it:** a recovery whose owner answers in another way than
by a fixed delay behind the instruction, or a figure that is to read the
owner's answer as part of the recovery.
