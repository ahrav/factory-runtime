## 2026-12-23: The PostgreSQL major is the newest stable one

**Decision:** the pinned major of PostgreSQL is 19, in the place of 17 in "The
pinned stack, and the local stack as processes of the caller"; the rest of
that entry stands. The pin follows the newest stable major: once PostgreSQL
releases one and `./check.sh` passes on it, the pin moves.

**Reason:** the project's owner asked for the latest PostgreSQL. 19.0 is the
newest stable release, and Amazon Linux 2023 packages it. The cluster of
`./check.sh` is made for one run and removed behind it, so no stored data
moves from one major to the next.

**What would change it:** a support statement of Temporal that excludes the
major, or a failure of `./check.sh` on it.
