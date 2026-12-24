## 2026-12-22: A passed read whose evidence cannot be read is a failed attempt, and the example's applier clears a stopped run's stage files

**Decision:** the worker reads a verifier's evidence for its two items behind
its syncs, and evidence that it then cannot open or read to its end is an
error that names the path. A read whose command passed ends its attempt with
that error, `failed`, with no evidence and no item, so the record reads again
under the count of reads it has; a read whose command failed keeps its own
failure, with that error ahead of it, and names no evidence either. An item
with no value, or with white space alone, states nothing, as an item whose
first line is too long does, and no later line takes its place.

The example's applier, once it holds the target's lock, removes each file
under its two stage prefixes. Each run makes, renames and removes its stage
files under that lock, so one that stands there is a stopped run's. A removal
that fails leaves the file, says so in the run's log and fails no run, since
a left stage file changes neither the dashboard nor a stored version. A
request's result laid at such a name is removed as well: the README and the
applier's header reserve the names.

Limits of the example's two scripts that stay, by the row that names each:

- Issue 65, round 2, C47, with round 1, C54: a failed `tr` over an empty copy
  reads an empty dashboard, and `absent` is true of what was read; over a copy
  that holds a byte it fails the read.
- Pull request 54, round 1, C59, and round 2, C51: the applier checks the
  stored version as the shell gives it, with no NUL byte and no line end
  behind it, and reads that file whole. The applier alone writes the file.
- Pull request 54, round 1, C56, and round 2, C11: a pipeline has its last
  command's status. The version goes to `dd` in one write of at most 19 bytes,
  which a pipe takes whole or not at all, so a `printf` that failed ahead of
  `dd` would store an empty version, which ends each later run at status 1 and
  admits nothing.
- Pull request 54, round 1, C2, and round 2, C32: `request` admits a result
  at one of the applier's names, since the runtime does not know what names a
  target's applier keeps.
- Pull request 54's own review, 1: a replaced dashboard keeps its mode bits
  and no access list, owner or group, as the header and the README say.
- Issue 65, round 1, C55, and round 2, C44: the verifier holds each line that
  ends with the request's mark in memory.
- Issue 65, round 1, C56, and round 2, C42: a quoted line that is no UTF-8
  text makes the evidence no evidence, so the read fails and states nothing.
- Issue 65, round 2, C46: a relative `TMPDIR` under a working directory near
  the longest path fails the read.
- Issue 65, round 2, C43: a verifier killed at its limit leaves its copy of
  the dashboard in the worker's temporary directory.
- Issue 65, round 2, C36, with the check of the repair of C8: no case fails
  where the reader of the items holds more than one line of 257 bytes.

**Reason:** a passed read with no items completed an update behind a
completed application, with a path to evidence that nobody could read; the
failed attempt costs one more read under the present count. A stage file left
behind a kill stayed in the target for good.

**What would change it:** a target whose applier keeps its stage files outside
the lock, or a verifier whose evidence is read elsewhere than from a file.
