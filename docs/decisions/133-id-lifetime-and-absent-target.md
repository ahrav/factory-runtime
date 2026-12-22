## 2026-12-22: An id's lifetime at the target, and an install at a target that does not stand

**Decision:** part 4 of `docs/contract/v0.md` states two things that it left
to a second applier, of issue 133's places 2 and 3. A request id names one
update at a target for as long as the target stands: a caller gives no target
the same id twice, in any namespace or behind a namespace's retention, an
applier removes no stored version, two ids that the target's store cannot
tell apart count as one, as two that differ by case alone do at the example's
store on a target that folds case, and an applier keys its store and its
exclusion by the target it changes: a file or a directory by what its path
resolves to, and a target that a path maps to, such as a service, by that
target. An install stores the
version where its application would make the target: in a store that stands
without the target, or by making the target, empty, where the store stands
inside it; it ends above status 0 where the application would fail as well.
So an install at a target that does not stand ends in one of three ways: a
store; an end above status 0, behind whose spent attempts the duty stays
`moving` until a transfer or the handoff takes a further version or the
request's deadline fails the update; or a refusal at status 3 with evidence,
which fails the stage at once. The shipped applier keeps every entry, keys its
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
