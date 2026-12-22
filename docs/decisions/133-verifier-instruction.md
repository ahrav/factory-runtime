## 2026-12-22: The verifier's instruction fits a target that marks no line

**Decision:** the verifier's instruction reads "Read the target yourself", and
lets a verifier state `- found: absent` only where a complete read of the
target finds the change of the request nowhere: in a target that marks a
change's line as the example's does, no line that ends with `(request <id>)`;
where the target's applier marks nothing that the read can find, the verifier
states no finding and ends above status 0. Its other sentences and its list
stay as they were. Part 4 of `docs/contract/v0.md` states the instruction anew
and says how a verifier's author reads it: the suffix is the example's mark
alone; a verifier uses the evidence its own target gives for the request, where
that evidence is the change or is written in one step with it; a check that
passes states `present` at a target of every kind; and a change found in part
is no finding. The change touches the verifier's instruction alone. The words of
the assignment's and the applier's instructions are unit (a) of issue 156, which
also says "the target" in the verifier's text and keeps that text as this change
leaves it. This change settles the verifier's part of issue 133's row C30, and
the issue stays open for the assignment's target.

**Reason:** the suffix is how the example's applier writes a change into the
example's dashboard. A verifier that kept the earlier words over a target that
marks no line, a row of a database or a service, found no such line in a
complete read and stated `absent` of a target that can hold the change. The
runtime takes that word as true: behind a failed application the next
application starts, and a verification whose reads state it alone fails the
update with `absent`. A read with no finding is made again, and where none of
them states a finding the result reads `unread`, which says nothing of the
target. The price: behind a failed application over such a target no further
application starts, also where a person who reads the target could tell that
the change is not there. The instruction is rendered anew for each read and
reaches the engine in no activity's input, so no command and no payload of the
workflow changes.

**What would change it:** an adopter whose target marks nothing and whose read
can still prove the change's lack, to whom the price is shown to cost: the
words would then ask what the read can establish, and not what the applier
marks; or a field of the request that names the target's mark.
