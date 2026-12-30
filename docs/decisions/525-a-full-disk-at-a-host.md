## 2026-12-30: A disk that does not take a release stops it for no other host

**Decision:** The store's own copy of a release, its record of a check or its lay can fail because of this host's disk. The trial of the release then waits at
this host, and no other host loses the release. A program of the campaign or of the release that fails for want of room fails the release, as before.

- **The store's own errors count by their kind.** A copy, a record or a lay that ends with no space, no quota, a read-only file system, or a failed read or
  write is no word on the release. The verifier that runs the checks is the store's own program too. Where such an error keeps it from its result, it ends
  with the number of that error, and a failed check ends it with 1. A line of its log that the disk does not take changes nothing. So the pass tells the
  two apart without the output, to which the checks write as well.
- **The words of a program do not count.** An error that a machine far away returns can read like one of this disk. Where the last words of a failed check,
  `after`, `renew` or `used` end so, the store adds `, in the words of the program`, and the failure counts as any other. A refusal of `ready` is a wait in
  any case and keeps its text.
- **A lay that the disk ended ahead of its last record leaves the campaign's go in force.** New files can stand in the directory by then. An error behind
  that record can leave the go spent.
- **A try that the disk ended is not one of the three cut ones** that make a host a slow one.
- **`owed` says `waiting` for such a copy, check or lay**, and for a record of the pass itself, since the campaign has nothing to repair.

**Reason:** `kit-store/README.md` said that a full disk at a host stops nothing. That held for the arrival of the archive, and for a result of the checks
that the store could not save. Where one failed write behind the arrival was recorded as a failed copy, check or lay, the trial at that host ended with
`failed`. The next `advance` then stopped the release for every host, and its publisher had to ship it again. Both a volume with a few MiB of room and one
injected error showed it at `59b0f8e2`.

**What it costs:**

- A stage waits for a host with a full disk, as it does for a quiet one. While another stage is to follow, `fleet` calls such a wait a `FAULT of ours` behind
  an hour, or behind the release's `--rest` and ten minutes where that is longer.
- The answer of the checks can be what the disk does not take. The next pass then counts the checks as cut, as before, and three such passes in a row make
  the host a slow one.
- A host that goes back to a build without this rule during such a wait can call the trial failed, and that stays behind its next update. Where the next
  try comes due there first and ends well, the release runs.
- The pass and the verifier both have to know the status of a disk error. While one of them is of an earlier build, such an error fails a fresh trial.

**Tried and taken out: a look for room behind a failed program.** Behind a failed check, `after`, `renew` or `used` the store wrote 1 MiB in the places where
that program had its files, and a place without room counted the failure for the disk. Two forms were built, and each review found states in which the
host ended worse than without the look:

- A look by the verifier, inside the time of the checks. A slow home hid a failed check, and the release was promoted.
- A look by the pass, in a thread with five seconds. A limit on the size of files killed the pass at the write. A write that outlived its five seconds kept
  its file, and the bad release of the next campaign then waited for the host. A check that was stopped at its limit left its own files, so a release that
  filled the disk read as a full host. A check that removed its files left room, so a full disk was not seen.

The cause is one: the look measures the disk at another time than the program met it, and the store cannot know who filled it. So a check, an `after` or a
`used` that fails on a nearly full disk still stops the release for every host. A disk that stays full does not: it does not take the answer of
the check either, and the trial waits. The form to try next is a look ahead of the program, which starts none where the store has no room.

**Not taken:**

- A failed read or write that a program meets. The store cannot tell it from another failure of the program, so it fails the release as before.
- A start that took the campaign's own program for an error of the disk. It fails the release as before.
- The word `slow`, with which a release goes on without the host. It stops a release that is slow at its first host.
- The first pass of a new program of the store. The unit behind a failed pass knows only that it failed, so an error of the disk there still counts as a
  failure of that program.

**What would change it:** a release that a check, an `after` or a `used` stopped at a host with little room, and that runs well elsewhere.
