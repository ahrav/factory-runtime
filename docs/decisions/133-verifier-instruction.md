## 2026-12-22: The verifier's instruction fits a target that marks no line

**Decision:** the verifier's instruction reads "Read the target yourself", and
lets a verifier state `- found: absent` only where a complete read of the
target finds the change of the request nowhere: in a target that marks a
change's line as the example's does, no line that ends with `(request <id>)`;
where the target's applier marks nothing that the read can find, the verifier
states no finding and ends above status 0. Its other sentences and its list
stay as they were. Part 4 of `docs/contract/v0.md` states the instruction anew
and says that the suffix is the example's mark alone, and that a verifier uses
the evidence its own target gives for the request, such as a row keyed by the
request's id. This closes the row C30 of issue 133.

**Reason:** the suffix is how the example's applier writes a change into the
example's dashboard. A verifier that kept the earlier words over a target that
marks no line, a row of a database or a service, found no such line in a
complete read and stated `absent` of a target that can hold the change. The
runtime takes that word as true: behind a failed application the next
application starts, and at the verification the update fails with `absent`. A
read with no finding is inconclusive, so it is made again, and once the reads
are spent the result reads `unread`, which says nothing of the target.

**What stays:** the holder's, the applier's and the install's instructions keep
every byte, the word "dashboard" in the first two among them. A duty is
resumed from the files an earlier run left, counted by their exact bytes, so a
changed word there would make a standing file another one. The verifier's
instruction is rendered anew for each read and reaches the engine in no
activity's input, so no command and no payload of the workflow changes. The
example's verifier keeps its behavior, since its target has the mark.

**What would change it:** a field of the request by which an adopter names its
target's mark, which the instruction would then quote in the example's place;
or a change of the format of a duty's files, with which the other three
instructions can drop the word "dashboard".
