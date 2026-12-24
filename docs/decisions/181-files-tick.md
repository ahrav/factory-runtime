## 2026-12-24: The files' tick is two ticks of the kernel's slowest clock

**Decision:** a recovery of the workload is refused where the result of an
update open at the kill appeared more than 20 ms ahead of it. The entry of
2026-12-22, "A comparison is read from whole lines alone and built from a tree
that equals its commit", set that bound at "a tick of the files' clock, 10 ms";
the rest of that entry stands. The workload's identifier stays
`dashboard-update-2`.

**Reason:** a file's change time is the kernel's coarse clock. At a tick the
kernel moves that clock by whole ticks alone and keeps what is left over, so
the change time stands behind the last tick by up to one tick more, and under
two ticks ahead of the clock itself. A kernel of 100 ticks a second is the
slowest that Linux offers on arm64 and amd64. A bound of one tick could so
refuse a recovery whose result appeared at the kill's own moment. The change
moves no figure: a run that the earlier bound took reads as it did, and one
that it refused between the two bounds reads 0 s to that result.

**What would change it:** a kernel whose tick is longer than 10 ms, or one
that stamps a file's change on the clock itself.
