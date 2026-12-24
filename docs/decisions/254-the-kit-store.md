## 2026-12-24: The kit store is a component of its own, with no server

**Decision:** a package of this workspace, `kit-store`, brings releases of kits
into the campaigns of a host. It holds setup, removal, the start of a campaign's
programs, the delivery from the publisher to each host, the cleanup and its own
updates. It uses this library's deployment records without the Temporal client,
which the feature `temporal` now holds and which stays on by default. One
installation serves one host, with a store for each campaign's use of a kit.

A start becomes the program of the last release that passed, and the campaign's
own program where the store cannot give one. A host takes a release only with the
publisher's signature, since every host can write to the channel. The cleanup removes a
release only where every record reads and no record, job or process needs it.

A kit whose programs find their campaign by the place they stand in is laid as
files in that directory. A lay ends with all of a release or none. A job can read
files of both between two of its renames, behind a killed lay until the next pass,
and while the campaign's own test of the lay runs, so a campaign can name the
moment. A campaign's own change stays, and a release that changes the same
file waits whole. A campaign can make its changes a revision of its own, and a
release replaces a revision only where its publisher states that it holds that
revision. For a kit that is laid as files, the store refuses that statement where a
file of the release is again as it was ahead of the campaign's change. For any other
kit the statement alone decides.

**Reason:** a campaign's host has no server of Temporal, and an update must
arrive there while the campaign's own kit is broken. A copy of this code inside
each kit would change with that kit. The factory publishes and the runtime
adopts, and both need the same record of what a host runs.

**What would change it:** a second host that needs the records of the first, or
a kit whose release needs an ordered change of the campaign's state. A kit whose
programs take the campaign's directory as an argument needs no lay: a link to the
release's tree moves in one step.
