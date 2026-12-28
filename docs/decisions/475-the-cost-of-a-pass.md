## 2026-12-28: A pass reads each release once

**Decision:** the publisher keeps beside its key which tree each numbered release has, by the version of the object. A look for a tree
lists `KIT/releases/` once and reads the releases that are new, that changed, or that have this tree.

- **The file decides which reads are left out, and nothing else.** A release is passed over only where the listing shows the version that
  was read before and that version has another tree. Whether a release was withdrawn, which archive it has and who signed it come from the
  channel at each look. So a file that is missing, broken, closed, of another channel or of another key costs reads and changes no answer.
  Whoever can write beside the key can falsify it, as he can the publisher's copy of the head.
- **An entry goes in behind its signature.** The record has to be by the present key and stand under its own number, kit and channel. A
  record by another publisher is therefore read at each look, and the pass still finds that this machine was replaced.
- **The looks stay where they were:** ahead of the first release, ahead of each upload and at the clearing up behind it. The look between
  the upload and the signature, under the turn of the key, uses no file. It reads each release of the tree again, so a withdrawal that
  came behind the listing counts.
- **A listing that fails costs reads as well.** It can have 2,000 rows more than the kit has releases, so a writer who fills that place
  makes a pass slow and stops none. It is left out where it saves no more calls than it costs.
- **The file is `KEY.trees.SUM`,** one for each channel in a bucket, with mode 600. An entry takes about 120 bytes, so 1,000 releases take
  120 KB. It is replaced in one step, so a kill leaves the last whole one. Two calls that write at once can lose entries, and the next look
  reads those releases again. A channel in a directory has no such file.
- **`owed` in the gate uses it too.** The command `owed` has no key and reads as before.

**What was measured,** with the made bucket of the tests, a debug build, one kit and one host in each channel. `cost::table` prints it.
The file is there from the second pass that ships.

| Channels | Releases | Pass without a candidate | First pass that ships | Each later one | `ship` by hand | Refused behind its upload | Approved tree waits | Approved tree ships |
|---|---|---|---|---|---|---|---|---|
| 1 | 1 | 3 | 30 | 33 → 30 | 18 → 16 | 37 → 29 | 14 → 12 | 47 → 36 |
| 1 | 50 | 3 | 177 → 79 | 180 → 30 | 67 → 16 | 184 → 29 | 63 → 12 | 243 → 36 |
| 1 | 200 | 3 | 627 → 229 | 630 → 30 | 217 → 16 | 634 → 29 | 213 → 12 | 843 → 36 |
| 1 | 1000 | 3 | 3027 → 1031 | 3030 → 33 | 1017 → 17 | 3034 → 32 | 1013 → 13 | 4043 → 40 |
| 2 | 1 | 6 | 70 | 76 → 70 | 36 → 32 | 64 → 51 | 23 → 21 | 99 → 79 |
| 2 | 50 | 6 | 364 → 168 | 370 → 70 | 134 → 32 | 309 → 51 | 72 → 21 | 442 → 79 |
| 2 | 200 | 6 | 1264 → 468 | 1270 → 70 | 434 → 32 | 1059 → 51 | 222 → 21 | 1492 → 79 |
| 2 | 1000 | 6 | 6064 → 2072 | 6070 → 76 | 2034 → 34 | 5059 → 56 | 1022 → 22 | 7092 → 86 |

Each cell has the starts of `aws` before and after this change, or one number where both are the same. With 1,000 releases in two channels a
pass that ships took 6.1 s before and 0.7 s after. The made `aws` takes a few milliseconds, and a real one takes far longer, so the
starts are what counts.

**Reason:** the calls grew by three for each release and channel, and most of the CPU time of a pass is the start of `aws`.

**What stays:** a listing has 1,000 rows, so each further thousand releases adds one call for each look. `withdraw` and `rotate` are
calls by hand and read each release. Behind `rotate --stolen` the earlier releases stay under the old key, so each look reads them.

**What was not taken:** an index object in the channel would need a signature and a rule for a writer who shows an old one. A bound on how
far back a tree counts would let a withdrawn tree ship again.

**What would change it:** a store whose version of an object can stay the same while its bytes change.
