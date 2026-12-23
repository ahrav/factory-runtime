## 2026-12-23: A workshop adapter in the shell, pinned to v0.1.0 by a release's name and a binary's sum

**Decision:** `adapter/workshop.sh`, one program of POSIX `sh`, connects a
factory that keeps its duties and their holders as plain files to the release
`v0.1.0`: `start` writes one request from one line of the table and runs it,
`deliver` carries each instruction to its holder's directory once, and `bring`
sends a holder's own answer file, whose bytes are the instruction's answer
line. It answers for nobody. Its pin is the release that the factory's profile
names and the sha256 of the binary that the factory built, checked ahead of
every act of every command. A holder's place is another party's directory: the
adapter follows no link there, replaces nothing and opens each file with no
wait. It reads an entry's kind by a test of the name ahead of the open, so an
entry swapped behind the test is read as bytes, through no link.
`bring` runs the runtime's `answer` under coreutils' `timeout`, at 30 seconds,
and takes an answer file of at most 256 bytes, of which it reads 257 to tell a
longer one; both are working values. A
profile is also refused where its target lies inside the holders' places. The
adapter holds no lock.

**Reason:** the shell reaches a pinned release by its commands and files alone,
where a program that links the library would speak for the head. The release's
binary states no version, and two builds of one source differ, so a sum that
the factory recorded is what can be checked. The release's commands set no
bound of their own, so a server that does not answer would hold a run. A holder
who can write in the target reaches a finding of issue 12. An answer sent twice
counts once. Two runs of `deliver` at once share one staging name: they can
leave no copy until the next run, and a run killed meanwhile can leave a cut
copy with a receipt.

**What would change it:** a release whose binary states its version, which adds
that word to the check; a factory whose runs overlap, which asks for a lock; a
holder's place whose files need a program that reads the kind of the file it
opened; or an id and a holder's name whose answer line passes 256 bytes.
