## 2026-12-22: An install's and an application's instruction is durable ahead of its command's start

**Decision:** for an install and an application, and for no verification, the
runner syncs the attempt's `instruction.md` through the handle that wrote it,
then each directory from the attempt's up for as long as the worker can make a
name in the next one, whatever stood ahead of the attempt, and starts the
command behind the last of them. The walk ends, with that directory unsynced,
at the first above it in which the worker can make no name, or behind the
root's sync. A line of the attempt's `output.log`, written ahead of the start,
says where it ended. Each take of the hold makes the same walk from the
result's directory, also over a hold of its own that stands, and a laying from
`assignments`; for them this changes the entry of 2026-12-21 on an end that
names a file, whose walk went up to the deepest directory that stood. A stage's
evidence and a reply's result are synced as that entry has it.

A sync that fails is a refused making of the attempt's files: no
command started, the runner removes the files it made and the attempt's
directory where the system lets it and nothing else stands there, and the
attempt makes its files again a second later while its allowance stands, so the
failed sync takes no number of an attempt whose directory went. The syncs of
the making that starts the command take
none of its limit; an earlier making's time, its syncs and the wait behind it,
is taken off. The
crate's activities ask for them; the public `run` syncs nothing, as before.

This lifts one limit of the entry of 2026-12-22 on a resume that refuses a set
shown to be behind (`docs/decisions/52-behind.md`), that an attempt's
instruction is not synced ahead of its command: it holds no more for an install
or an application that a build with this change starts, and what stays of it is
an instruction that an earlier build's install or application left unsynced, and
the names of the path above the walk's end, which are their makers' to have
synced.

The signals of the stack's cases go to a process by its number and its start,
read again just ahead of the signal, and a record in `/proc` that cannot be
read fails a case where it read as an ended process.

A directory that an earlier call or attempt created and left unsynced, as one
whose worker was killed between the create and the sync, or that another update
makes meanwhile, is covered by this walk: a name that the runtime made lies in
a directory in which the worker can make a name, so the next walk syncs that
directory, though it finds the name standing and cannot tell who made it. So the
walk needs no bound noted ahead of a create or handed on to a later try. What the
guarantee rests on is the directories of the path in which the worker can make
no name: another party made the path's names there, and they must stand
durable.

Whether the worker can make a name in a directory is asked of the kernel, by
`faccessat2` for a write and a search with the worker's effective ids, through
`rustix`, by which the runtime makes its other calls that the standard library
lacks. It answers for mode bits, access lists, capabilities, a read-only mount
and the immutable attribute alike, and leaves no entry behind, as a trial
create would. `EACCES`, `EROFS` and `EPERM` are its "no". Where no answer can
be had, the directory counts as one that takes a name: it is synced, or its
failed sync refuses the start, so an unanswered question costs a sync or a start
and never the guarantee. Any other error is no answer, and so is an `EPERM`
behind which the bare question whether the directory stands gets no answer
either, by an `EPERM` again, which is how a filter of system calls refuses a
call it does not know, or by any other error but that the directory does not
stand. A case holds each pair of answers, handed to the code in the kernel's
place; a run under a filter that gave a take `EPERM` and then `EIO` at every
directory synced each of them up to the root.

A directory that takes a name from the worker and cannot be opened for its sync
refuses the start, as a failed sync does, and so each take and laying below it:
the runtime could have made a name there that no sync reached.

Limits of the walk:

- It goes up from the directory that the path leads to, with each link and `..`
  resolved, since a word of the path can name a directory that does not lie
  above the result; so the name of a link on the path is the caller's.
- A directory whose rights were narrowed behind the runtime's making of a name
  in it ends the walk, and that name stays as it was.
- On Linux older than 5.8, which has no `faccessat2`, the question is asked with
  the worker's real ids, by which a worker of another user than root that holds
  a capability to write everywhere reads "no" where it could make a name.

Limits that stay, by the row that names each:

- Pull request 99, round C23; later review, first run C1 and C4; round C1 with
  second run C23: the limit's timer counts from its own thread's start, reads
  its expiry and not the leader's end against the limit, and is told of that
  end ahead of the signal to the group. A command can so have a moment more
  than its limit, or read as stopped in the moment of it, and no case tells the
  order of the two, whose window is one call of `kill`.
- Pull request 99, later review, first run C21: the members in the cases of the
  leader's end wait at a gate, so a kill that comes late, inside 2 seconds,
  passes them.
- Pull request 99, round C11 and round C40: a worker that a case holds by
  SIGSTOP stays behind a `./check.sh` that is interrupted inside that hold, and
  the stack's dynamic configuration takes no checkout path with a byte outside
  UTF-8.
- Pull request 84, C1: the case of a failed applier's output reads the history
  as debug text, which hides the middle of a long payload.
- Issue 65, round 2, C27: an attempt's number is read from any entry named
  `attempt-<n>`, a file's or a link's too, so the next attempt's number is
  past it.

**Reason:** the applier's writes at the target are durable once it returns,
and the instruction that states them was synced by no step, so a loss of power
could leave a version or a change at the target that no file of the duty
stated, and a reader of the duty's own files would find the target ahead of
them.

A walk that ended at the deepest directory that stood ahead of its own call
ended below a name that an earlier call had made and never made durable, and
started the command: a loss of power could then take the result's directory,
with the instruction in it, behind a changed target.

**What would change it:** a target whose command must start within a bound
that the host's syncs do not keep, a duty whose files are read from another
place than the result's directory, or a host on which a directory above the
result's takes the worker's names and must stay closed to its reads.
