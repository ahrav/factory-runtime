# Decisions

An entry is a heading with its date (UTC) and its subject, then `Decision`,
`Reason` and `What would change it`; entries stand oldest first; a later entry
that changes an earlier one names it, and the earlier one stays as written.

## 2026-12-20: The first increment and what waits behind it

**Decision:** the project builds first its foundation (its records, the pinned
stack, one command for the checks) and one dashboard update from request
through assignment, application, independent verification and the reply, on
real local Temporal and PostgreSQL, finishing when the lead stops. Behind it
wait, in the order of what builds on what: the duty contract (one record a
duty, transfer of authority, stable ids, adapters), the checkpoint and
scaling, verification depth, performance figures, and the first release.

**Reason:** the first increment builds what the others share, and the duty
contract is specified against working code.

**What would change it:** a first outcome that cannot run on the local stack.

## 2026-12-20: The pinned stack, and the local stack as processes of the caller

**Decision:** Rust 1.99.0, the Temporal Rust SDK 1.4.0, the Temporal server
v1.32.4 from its release archive held to its sha256, and PostgreSQL 17; one
command starts the server and a PostgreSQL cluster as processes of the caller
on the loopback address, with no container runtime, no root and no system
service, and stops and removes what it started.

**Reason:** building, testing and running the example need no cloud account
and no Kubernetes.

**What would change it:** a support statement of Temporal that excludes the
PostgreSQL major.

## 2026-12-20: The license: MIT as a working assumption, applied by the first release

**Decision:** no license file enters ahead of the first release, and
`publish = false` stays in `Cargo.toml` until then; the first release's change
lands the file `LICENSE` with the MIT text and the `license` field of
`Cargo.toml`, unless the project's owner has named another license by then.

**Reason:** the owner names the license; MIT is the license of the Temporal
server and of the Temporal Rust SDK.

**What would change it:** the owner's word.

## 2026-12-20: The live step of the first outcome is set aside

**Decision:** the first outcome is delivered as the runnable local integration
with a plain file as its dashboard target; the README is to record the
outstanding live step, and the example's result is to read live adoption as
`pending`.

**Reason:** the work that builds the runtime holds no live access to a factory
dashboard, and the runtime authorizes none of its own uses.

**What would change it:** the adopting factory's own check granting one live
target for a pinned release.

## 2026-12-20: A change of the tracker keeps its approval gate

**Decision:** the Mutation Gate of `docs/agents/issue-tracker.md` holds over
"Don't ask" in the section "Ownership and autonomy" of `AGENTS.md`; the
approval comes from a maintainer or from the party a maintainer gave
publication to, and that party is another than the one that drafted the set.

**Reason:** the gate is the narrower rule, and an issue is public text that an
edit does not take back.

**What would change it:** the owner's word.

## 2026-12-20: What "CI is green" means while no hosted check runs the project's checks

**Decision:** "CI is green" in `AGENTS.md` means that the checks the README
names have passed at the pull request's head, with each command and its result
in the pull request's body; a passing secret scan alone is not that.

**Reason:** the tree holds no workflow, so no hosted check on a pull request
runs the project's checks.

**What would change it:** a hosted check that runs the README's checks on each
pull request.
