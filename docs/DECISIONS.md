# Decisions

Each entry records one decision of the project. An entry is a heading with its
date (UTC) and its subject, then three parts: `Decision`, `Reason` and `What
would change it`. Entries stand oldest first. A later entry that changes an
earlier one names it, and the earlier one stays as written.

## 2026-12-20: The first increment and what waits behind it

**Decision:** The project builds first its foundation (its records, the pinned
stack, one command for the checks) and one dashboard update from request
through assignment, application, independent verification and the reply, on
real local Temporal and PostgreSQL, finishing when the lead stops. Behind it
wait, in the order of what builds on what: the duty contract (one record a
duty, transfer of authority, stable ids, adapters), the checkpoint and
scaling, verification depth, performance figures, and the first release.

**Reason:** The first increment builds what the others share, and the duty
contract is specified against working code.

**What would change it:** A first outcome that cannot run on the local stack.

## 2026-12-20: The pinned stack, and the local stack as processes of the caller

**Decision:** Rust 1.99.0, the Temporal Rust SDK 1.4.0, the Temporal server
v1.32.4 from its release archive held to its sha256, and PostgreSQL 17. One
command starts the server and a PostgreSQL cluster as processes of the caller
on the loopback address, with no container runtime, no root and no system
service, and stops and removes what it started.

**Reason:** Building, testing and running the example need no cloud account
and no Kubernetes.

**What would change it:** A support statement of Temporal that excludes the
PostgreSQL major.

## 2026-12-20: The license: MIT as a working assumption, applied by the first release

**Decision:** No license file enters ahead of the first release, and
`publish = false` stays in `Cargo.toml` until then. The first release's change
lands the file `LICENSE` with the MIT text and the `license` field of
`Cargo.toml`, unless the project's owner has named another license by then.

**Reason:** The owner names the license. MIT is the license of the Temporal
server and of the Temporal Rust SDK.

**What would change it:** The owner's word.

## 2026-12-20: The live step of the first outcome is set aside

**Decision:** The first outcome is delivered as the runnable local integration
with a plain file as its dashboard target. The README is to record the
outstanding live step, and the example's result is to read live adoption as
`pending`.

**Reason:** The work that builds the runtime holds no live access to a factory
dashboard, and the runtime authorizes none of its own uses.

**What would change it:** The adopting factory's own check granting one live
target for a pinned release.
