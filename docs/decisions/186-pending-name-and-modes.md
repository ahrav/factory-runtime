## 2026-12-22: A folding rule that cannot be read refuses the output, and a request's path through a process's own link lends no bits

**Decision:** this entry changes two earlier ones, which stay as written.
Of "`record` refuses an output at the result of the request it reads"
it changes the sentence on a file system that answers the attribute's
call as not supported: such an answer tells nothing of the directory, so
where the result's name and the output's are one but for case, `record`
ends at status 1 with `<out>: not compared with the result: <error>` and
writes nothing, as for any other failed lookup. A clear attribute tells
nothing either, but on ext4, F2FS and tmpfs, which fold a directory by that
attribute alone, and on Btrfs, which folds none: XFS, NTFS3 and HFS+ can
fold case by a setting of the volume or the mount and leave the attribute
clear. A name that the file system's folding joins to a pending result's
and lowercasing does not stays not told. Of "What the runtime creates for a
request takes the request file's access bits" it changes which path lends:
one that passes a link held by a proc file system, itself or through another
link's target, gives 600 and 700, as a path that names no regular file
does. Those are `/proc/self`, `/proc/thread-self` and every link below
a process's directory, and so `/dev/fd`, `/dev/stdin`, `/dev/stdout` and
`/dev/stderr`. A failed look at a link of the path, or at the file system
that holds it, gives 600 and 700 too. Such a request is still accepted,
and its carried text still drives the update. A stage's attempt looks the
modes up at each making of its directory and files, also behind a refused
making. One making shares one lookup over its directory, its instruction
and its log, as one recursive creation and the retry of a staging name
do: a request file narrowed between that lookup and its creation is not
followed. Each making also looks at the stage's three directories for a link
of its own, and a look that the system refuses is ridden out as a refused
making is. The mask is the creating thread's own umask, read in one place,
which the refusal of a mode short of an owner bit names as well, and 077
where the thread's status states none. `record --out` syncs nothing, and it
passes over a staging name that is the result's under a rule that folds
case, the same bytes or the same name lowercased, so a directory whose
folding joins two names that lowercasing does not can still join the two.

**Reason:** issue 186, unit (a). The kernel has file systems that fold case
and do not support the call that reads the attribute, and there the read-out
could take a pending reply's name, behind which the update ends with no
result. The refusal costs a caller on such a file system one output name. A
link of a process's own names in the worker another file than in the
command that sent the request; where that file holds the same text at wider
bits, the request's text came to stand readable by others than its submitter
let read it. The links are told by the file system that holds them and not
by `openat2` with `RESOLVE_NO_MAGICLINKS`: that call needs Linux 5.6 and a
sandbox that admits it, a host without it would give every request 600 and
700, and it passes `/proc/self`. The modes of an attempt were looked up once
ahead of all its makings, up to 60 seconds ahead of the last. So was the look
for a link, which took a refused look for no link, and a later making then
started the command behind one.

**What would change it:** a call that tells whether a directory joins two
names; a request that states who may read its files; or a request whose file
travels as a handle.
