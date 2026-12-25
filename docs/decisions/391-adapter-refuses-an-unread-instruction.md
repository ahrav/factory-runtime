## 2026-12-25: The adapter's `deliver` refuses where a laid instruction cannot be read as the runtime lays it

**Decision:** `deliver` of `adapter/workshop.sh` ends at status 3, with one line
that names the path and with nothing of the id delivered, where
`run/assignments` stands and cannot be listed or searched, where `run` or a
holder's directory in `run/assignments` cannot be searched, or where an entry at
an instruction's name, whoever's it is, is a link or no regular file. It tests
the kind ahead of any open. A tree that does not stand yet stays at status 0
with no line. `bring` goes on over each of these, its line held to the versions
that it could read. The tests are the shell's own, and the text of a tool's
error is not read: an instruction whose lookup or listing fails where these
tests show no cause can still count as not laid, which part 11 of the adapter's
document states as a limit.

**Reason:** `deliver` carries an instruction only while no higher version is
laid, and an entry that it could not read counted for nothing (issue 391). A
run then ended at status 0 with a lower version carried, or with nothing
carried and no line, and no line told the factory of the instruction that was
not read. The runtime lays each instruction as a regular file in directories
that are no links, so no laying of its own that succeeded leaves an entry that
is refused by its kind. `bring` needs no such refusal: the runtime judges each
answer by the version that it laid, and an answer that waits comes off its
holder's time.

**What would change it:** a runtime that lays an instruction in another form
than a regular file; or an adapter in a language that reads the error of a
lookup, which could refuse at the failed lookup as well.
