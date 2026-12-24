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
entry swapped behind the test is read as bytes, through no link. A delivered
copy has the mode 644 whatever the factory's umask, so that a holder who is
another user can read it; the place's own mode says who else reaches it.
`bring` runs the runtime's `answer` under coreutils' `timeout`, which sends TERM
at 30 seconds and KILL five seconds behind it,
and takes an answer file of at most 256 bytes, of which it reads 257 to tell a
longer one; all three are working values. A profile is refused, at status 3 and
ahead of every file a command makes, if its places lie inside the work
directory or its work directory inside the places, as the paths resolve; if the
directory that holds the resolved profile file is at or below the places; or if
any of the binary, the table, the holders' file, the work directory, the target
and the profile itself lies inside the places by its resolved path, or has the
places among the directories of its path as given, made absolute, so that a
path which passes through the places is refused also where it resolves outside
them (D11 of issue 234). The cost: a factory that reaches one of its own files
through a link inside the places is refused at status 3 for every command of
the adapter and names the file's real path instead. The walk reads each path as
the profile gives it: a link of the factory's own, outside the places, whose
text leads through them is held by where it ends alone. What a holder lays
there then decides whether that profile is refused and which file it names, so
a factory lays no such link. An id with a holder's name
whose answer line can pass 256 bytes is refused as well. The
adapter holds no lock.

**Reason:** the shell reaches a pinned release by its commands and files alone,
where a program that links the library would speak for the head. The release's
binary states no version, and two builds of one source differ, so a sum that
the factory recorded is what can be checked. The release's commands set no
bound of their own, so a server that does not answer would hold a run. A holder
who can write in the target reaches a finding of issue 12. An answer sent twice
counts once. Two runs of `deliver` at once leave one whole copy.
D8 of the design note (issue 234) had each run remove one staging name for all
runs and make it anew, so a run could remove or link another's file: a pair
left no copy, and a killed run an empty one with a receipt. D8's sentence now
reads: the staging name is the run's own, by its process id, and the run that
made it alone removes it. A name that a killed run left stays in the place, and
a run of the same process id, as on another host over a shared place, passes the
place over at status 3 until it is removed.

**What would change it:** a release whose binary states its version, which adds
that word to the check; a factory whose runs overlap, which asks for a lock; a
holder's place whose files need a program that reads the kind of the file it
opened; or a factory whose ids and holders' names need an answer line above 256
bytes.
