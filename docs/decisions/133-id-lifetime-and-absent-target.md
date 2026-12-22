## 2026-12-22: An id's lifetime at the target, and an install at a target that does not stand

**Decision:** part 4 of `docs/contract/v0.md` states two things that it left
to a second applier, of issue 133's places 2 and 3. A request id names one
update at a target for as long as the target stands, a rule of this version of the contract: a caller gives no target
the same id twice, in any namespace or behind a namespace's retention, an
applier removes no stored version, two ids that the target's store cannot
tell apart count as one, as two that differ by case alone do at the example's
store on a target that folds case, and every applier of a target, by whatever
path or text it reaches it, sees one stored version for a request id, its
comparison, store and change interleaving with no other applier's. An install's
success means that the version is stored durably where a later lower version is
refused, and it foretells no application: at a target that does not stand, an
install's command stores the version, in a store that stands without the target
or with the target where the applier makes it, or ends above status 0, or
refuses at status 3 with evidence, as the applier chooses; none of the three
need mirror the application, and part 5 says what each end means for the duty.
The shipped applier keeps every entry, keys its
store by the file beside the dashboard, and ends at status 2 at a directory
with no dashboard, so neither point changes it. No code changes.

**Reason:** the instruction carries no namespace, so two namespaces that reach
one target share one entry of its store, and so does one namespace before and
behind its retention: a store that keeps every entry refuses a new update's
version 1 behind a closed update's version 2, which the caller avoids by an id
that no target has seen. A store or an exclusion keyed by the instruction's
text is two for one target where two requests spell its path two ways, since
part 2 keeps a `..` as it was spelled, and so is a store keyed by the path
where two paths reach one service. For the install, the runtime cannot
tell an install that can never pass from one that fails for a while, so the
contract names the three ends and leaves the choice to the applier, whose
application decides whether the target can be made; a transfer is the way on
behind spent attempts.

**What would change it:** for the id's lifetime, an adopter whose store's
growth is shown to cost, which would ask a rule on when a store may forget an
entry, a new behavior that this entry does not rule. For the install, a
target whose store can stand neither without it nor inside an empty one, or a
runtime that tells a lasting failure from a passing one and fails the update
ahead of its deadline.
