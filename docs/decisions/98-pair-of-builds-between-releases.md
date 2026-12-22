## 2026-12-22: The pair of builds to hold between two releases

**Decision:** the builds to hold between two releases are the two releases'
own, and only one of them serves a namespace while an update stands open:
every open update ends under the build that started it ahead of the other
build's first poll, in the move and again in its rollback
(`docs/UPGRADING.md`). The pair is held to `./check.sh` at the later release's
tree with `FACTORY_RUNTIME_REPLAY_BASE` naming the earlier release, which runs
the replay's case and the rehearsal of a cutover and a rollback
(`tests/stack/rehearsal.rs`) on that pair; a run that ends ahead of any
crossing compares nothing, and a pass lifts the rule for no pair. This states
what the entry "Replay is held between a head and its base" names as what
would change it, a release whose upgrade and rollback instructions name the
builds to hold; that entry stands as written for a head and its base.

**Reason:** the worker names its build to the engine with no worker
versioning, so two builds serve one task queue and either takes any task of
an open update. The stage and the rehearsal each cross one schedule at one
place, and an installation's updates meet other schedules and other waits: a
pass shows the crossings it ran and no other. The move from v0.1.0 meets one
more difference by the code, the read ahead of a retry that v0.1.0 does not
hold, so the rule holds there at either status of the run.

**What would change it:** worker versioning that routes an update's tasks to
the build that started it; or a release whose notes declare a break of replay
that an adopter crosses with updates open, behind the export at a safe pause.
