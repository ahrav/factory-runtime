## 2026-12-21: What the runtime creates for a request takes the request file's access bits

**Decision:** one function, `modes`, gives the modes of a request's new
entries from the file at the request file's carried path, read when they are
created, and only while that file holds the accepted request's bytes: the
path is absolute and resolves to a regular file, opened with no wait on a
writer, whose handle is a regular file and gives the request's text and then
its end. A file takes that file's read and write bits with owner read and no
execute bit, a directory owner `rwx` and the file's group and other bits with
search where read stands. Where the path is not absolute, resolves to no
regular file, cannot be opened or read, or holds other bytes, and where the
record names no request text, they are 600 and 700, the owner alone. Each
create call the runtime makes for a request is handed its mode: the attempt's
directories, `instruction.md` and `output.log`; the staging files of an
instruction and of the result, each looked up behind the directories' syncs;
each directory a laying and a reply create; and the staging file of `record
--out` where nothing stood, by the path and the text the record carries. No
mode is set behind a creation. The mode handed holds no bit that the creating
thread's umask masks, as `/proc/thread-self/status` gives it, and no group or
other bit where that gives none. `UpdateResult::write`, which has no request,
hands 600. An instruction laid in the place of a lower version's takes the
bits that both the mode it would take as a new file and the standing
instruction hold, and a mode short
of owner `rwx` for a directory the runtime creates in, or of owner read for a
file it reads back, is refused ahead of the entry (issue 124).

**Reason:** a request kept at mode 600 had its id, its change and its names
copied into files of 644 under directories of 755 at the usual umask (issue
83). A chmod behind the creation would leave the text readable for a moment,
and under a parent's default ACL the kernel applies no umask to a create
call's mode. A request at 644 under umask 022 gives 644 and 755, as before.
A file that came to stand at the request's path later, with another request
or other bytes, lent its bits to the older request's record and entries, and
a request file with an execute bit gave the files of text made for it an
execute bit (issue 124, part 1): only the accepted bytes lend bits now, and
a file of text takes none of execute. A replaced instruction came back at
the later worker's mode, wider than the one that stood, and under a umask
that masks an owner bit a worker made entries it could not use (issue 124,
parts 2 and 3), as the entry "A replaced instruction keeps no wider bits than
the one that stood, and a mode the worker cannot use is refused ahead of its
entry" states.

**What would change it:** a worker that runs as another user than the
requester, for whom equal bits name other parties; or a request that states
who may read its files.
