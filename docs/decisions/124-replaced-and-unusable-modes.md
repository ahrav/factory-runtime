## 2026-12-21: A replaced instruction keeps no wider bits than the one that stood, and a mode the worker cannot use is refused ahead of its entry

**Decision:** where a laying puts this holder's instruction in the place of
its own lower version's, `replace` looks the standing entry up with no link
followed ahead of staging and creates the staging file at the bits that both
the mode handed and the standing instruction's access bits hold, and the
group that the file system gives it at its creation, a set-group-id
parent's included, with the standing instruction's group not copied; another
entry at the name is refused, a lookup error other than `NotFound` is
reported, and a missing one takes the mode handed. An instruction that
already holds this version's bytes settles with no staging and keeps its
mode. A directory mode short of owner `rwx`, or a file mode short of owner
read where the runtime reads the file back, is refused on the creating
thread ahead of the first entry it would make: the reply and the laying
ahead of a directory that does not stand yet, the runner ahead of its
directories and files, and the writer of the result and of the instruction
ahead of its staging file. The refusal names the path, the mode, the owner
bits it lacks and the mask, the creating thread's umask or the fallback 077.
It judges the mode handed, not the permissions that result; an equal file
that needs no creation still settles, but for a reply whose `holds`, or the
hold in it, would be made at such a mode: it is refused at its take of the
hold (issue 77), writes nothing and is tried again with no bound, until the
first attempt of a worker whose umask leaves the owner's bits; a file-only
operation takes no refusal for its unused directory mode, and `record --out`,
whose file the runtime does not read back, keeps its rules.

**Reason:** an instruction that a worker at umask 077 laid at 600 came back
at 644 when a later worker at umask 022 replaced it across a transfer, with
no other party involved; and under a umask of 0200 or 0100 a worker made a
first directory it could not create in, which stayed for the retry, and
under 0400 a reply published a result its owner could not read (issue 124,
parts 2 and 3).

**What would change it:** a holder whose instruction must be readable by
parties the standing instruction did not admit, which the request would then
have to state; or a worker that sets its own umask.
