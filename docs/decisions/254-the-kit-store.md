## 2026-12-24: The kit store is a component of its own, with no server

**Decision:** a package of this workspace, `kit-store`, brings releases of kits
into the campaigns of a host. It holds setup, removal, the start of a campaign's
programs, the delivery from the publisher to each host, the cleanup and its own
updates. It uses this library's deployment records without the Temporal client,
which the feature `temporal` now holds and which stays on by default. One store
serves one host. The Temporal worker of continuous kit adoption works on the same
records under the same locks.

A start becomes the program of the last release that passed, and the campaign's
own program where the store cannot give one. A host takes a release only with the
publisher's signature, since every host can write to the channel. The cleanup removes a
release only where every record reads and no record, job or process needs it.

**Reason:** a campaign's host has no server of Temporal, and an update must
arrive there while the campaign's own kit is broken. A copy of this code inside
each kit would change with that kit. The factory publishes and the runtime
adopts, and both need the same record of what a host runs.

**What would change it:** a second host that needs the records of the first, or
a kit whose release needs an ordered change of the campaign's state.
